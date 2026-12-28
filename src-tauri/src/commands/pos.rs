use crate::{common, error::{AppError, Result}, models::{CheckoutInput, DocumentInput, Session}, money, permissions};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn checkout(connection: &Connection, mut input: CheckoutInput, user: &Session) -> Result<Value> {
    if input.on_account {
        permissions::require(user, "pos.on_account")?;
        if input.customer_id.is_none() { return Err(AppError::invalid("errors.onAccountCustomer")); }
        if let Some(due) = &input.due_date { if common::date(due)? < common::date(&common::today())? { return Err(AppError::invalid("errors.invalidDate")); } }
    } else if input.due_date.is_some() { return Err(AppError::invalid("errors.invalid")); }
    input.session_id = super::registers::counter(connection, input.session_id, user)?;
    if input.payments.len() > 20 { return Err(AppError::invalid("errors.invalid")); }
    money::rate(input.discount)?;
    if input.discount != 0 || input.lines.iter().any(|line| line.discount != 0) { permissions::require(user, "pos.discount")?; }
    for line in &mut input.lines {
        let product = super::catalog::product(connection, line.product_id)?;
        if !product.active { return Err(AppError::conflict("errors.inactiveProduct")); }
        let price: Option<i64> = connection.query_row("SELECT price FROM product_prices WHERE product_id=?1 AND price_level_id=?2", [line.product_id, input.price_level_id], |row| row.get(0)).optional()?;
        // An article without a price at this tariff is sold at the price typed at the counter.
        if price.is_none() && line.unit_price <= 0 { return Err(AppError::invalid("errors.priceMissing")); }
        if price != Some(line.unit_price) { permissions::require(user, "pos.price_override")?; }
        if line.tax_rate.is_some_and(|tax| tax != product.tax_rate) { return Err(AppError::invalid("errors.invalidTax")); }
        line.tax_rate = Some(product.tax_rate);
    }
    let mut payments = BTreeMap::<String, i64>::new();
    for payment in input.payments {
        common::method(&payment.method)?;
        money::positive(payment.amount)?;
        let amount = money::add(*payments.get(&payment.method).unwrap_or(&0), payment.amount)?;
        payments.insert(payment.method, amount);
    }
    let id = super::documents::save(connection, DocumentInput {
        id: None, kind: "ticket".into(), date: common::today(), customer_id: input.customer_id,
        price_level_id: input.price_level_id, discount: input.discount, lines: input.lines, note: None,
    }, user, true, input.session_id)?;
    let total = super::documents::get(connection, id)?.total_ttc;
    let tendered = payments.values().try_fold(0, |sum, amount| money::add(sum, *amount))?;
    if tendered < total && !input.on_account { return Err(AppError::conflict("errors.insufficientPayment")); }
    let cash = payments.remove("cash").unwrap_or(0);
    let noncash = tendered - cash;
    if noncash > total { return Err(AppError::conflict("errors.nonCashOverpayment")); }
    let applied_cash = cash.min(total - noncash);
    let change = (tendered - total).max(0);
    let number = super::documents::validate(connection, id, user)?;
    if input.on_account { connection.execute("UPDATE documents SET due_date=? WHERE id=?", rusqlite::params![input.due_date, id])?; }
    for (method, amount) in payments { super::documents::record_payment(connection, id, &method, amount, input.session_id, user)?; }
    if applied_cash > 0 { super::documents::record_payment(connection, id, "cash", applied_cash, input.session_id, user)?; }
    Ok(json!({ "id": id, "number": number, "change": change }))
}

fn refund(connection: &Connection, payload: &Value, user: &Session) -> Result<Value> {
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Selection { line_id: i64, qty: i64 }
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Input { #[serde(default)] session_id: Option<i64>, ticket_id: i64, lines: Vec<Selection>, method: String }
    let mut input: Input = common::decode(payload)?;
    input.session_id = super::registers::counter(connection, input.session_id, user)?;
    common::method(&input.method)?;
    let source = super::documents::get(connection, input.ticket_id)?;
    if source.kind != "ticket" { return Err(AppError::invalid("errors.invalidCreditSource")); }
    let selections: Vec<_> = input.lines.into_iter().map(|line| (line.line_id, line.qty)).collect();
    let id = super::documents::make_credit(connection, input.ticket_id, &selections, user, input.session_id)?;
    let number = super::documents::validate(connection, id, user)?;
    let total = super::documents::get(connection, id)?.total_ttc;
    if total > 0 { super::documents::record_payment(connection, id, &input.method, total, input.session_id, user)?; }
    Ok(json!({ "id": id, "number": number }))
}

pub fn handle(connection: &Connection, command: &str, payload: &Value, user: &Session) -> Result<Value> {
    match command {
        "pos_checkout" => checkout(connection, common::decode(payload)?, user),
        "pos_refund" => refund(connection, payload, user),
        "pos_recent_tickets" => {
            #[derive(Deserialize)] struct Input { #[serde(default = "common::default_limit")] limit: i64 }
            let input: Input = common::decode(payload)?;
            common::page(input.limit, 0)?;
            let mut rows = common::rows(connection, "SELECT id,kind,status,number,date,customer_id AS customerId,price_level_id AS priceLevelId,discount,total_ht AS totalHt,total_tax AS totalTax,total_ttc AS totalTtc,session_id AS sessionId,user_id AS userId,created_at AS createdAt FROM documents WHERE kind='ticket' ORDER BY id DESC LIMIT ?", [input.limit])?;
            for row in &mut rows { row["paid"] = json!(super::documents::paid(connection, row["id"].as_i64().ok_or_else(AppError::internal)?)?); }
            Ok(json!(rows))
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}