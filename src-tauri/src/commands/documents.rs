use crate::{common, error::{AppError, Result}, models::{Document, DocumentInput, DocumentLine, PrintData, Session}, money, numbering};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

pub fn owner(connection: &Connection, id: i64) -> Result<i64> {
    Ok(connection.query_row("SELECT COALESCE(payment_owner_id,id) FROM documents WHERE id=?", [id], |row| row.get(0))?)
}

pub fn paid(connection: &Connection, id: i64) -> Result<i64> {
    let kind: String = connection.query_row("SELECT kind FROM documents WHERE id=?", [id], |row| row.get(0))?;
    let value: i64 = if kind == "credit" {
        connection.query_row("SELECT -COALESCE(SUM(amount),0) FROM payments WHERE document_id=?", [id], |row| row.get(0))?
    } else {
        connection.query_row("SELECT COALESCE(SUM(p.amount),0) FROM payments p JOIN documents d ON d.id=p.document_id WHERE COALESCE(d.payment_owner_id,d.id)=?", [owner(connection, id)?], |row| row.get(0))?
    };
    money::integer(value as i128)
}

pub fn get(connection: &Connection, id: i64) -> Result<Document> {
    let mut document = connection.query_row("SELECT id,kind,status,number,date,customer_id,price_level_id,discount,total_ht,total_tax,total_ttc,note FROM documents WHERE id=?", [id], |row| Ok(Document {
        id: row.get(0)?, kind: row.get(1)?, status: row.get(2)?, number: row.get(3)?, date: row.get(4)?, customer_id: row.get(5)?, price_level_id: row.get(6)?, discount: row.get(7)?, total_ht: row.get(8)?, total_tax: row.get(9)?, total_ttc: row.get(10)?, paid: 0, lines: vec![], note: row.get(11)?,
    }))?;
    let mut statement = connection.prepare("SELECT id,product_id,sku,name,unit,qty,unit_price,tax_rate,discount,total_ht,total_tax,total_ttc,detail,measure FROM document_lines WHERE document_id=? ORDER BY id")?;
    document.lines = statement.query_map([id], read_line)?.collect::<rusqlite::Result<_>>()?;
    document.paid = paid(connection, id)?;
    Ok(document)
}

fn read_line(row: &rusqlite::Row<'_>) -> rusqlite::Result<DocumentLine> {
    Ok(DocumentLine { id: row.get(0)?, product_id: row.get(1)?, sku: row.get(2)?, name: row.get(3)?, unit: row.get(4)?, qty: row.get(5)?, unit_price: row.get(6)?, tax_rate: row.get(7)?, discount: row.get(8)?, total_ht: row.get(9)?, total_tax: row.get(10)?, total_ttc: row.get(11)?, detail: row.get(12)?, measure: row.get(13)? })
}

fn insert_line(connection: &Connection, document_id: i64, line: &DocumentLine, source_line: Option<i64>, origin_line: Option<i64>) -> Result<()> {
    connection.execute("INSERT INTO document_lines(document_id,product_id,sku,name,unit,qty,unit_price,tax_rate,discount,total_ht,total_tax,total_ttc,source_line_id,origin_line_id,detail,measure) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", params![document_id, line.product_id, line.sku, line.name, line.unit, line.qty, line.unit_price, line.tax_rate, line.discount, line.total_ht, line.total_tax, line.total_ttc, source_line, origin_line, line.detail, line.measure])?;
    Ok(())
}

fn save_totals(connection: &Connection, id: i64) -> Result<()> {
    let totals: (i64, i64, i64) = connection.query_row("SELECT COALESCE(SUM(total_ht),0),COALESCE(SUM(total_tax),0),COALESCE(SUM(total_ttc),0) FROM document_lines WHERE document_id=?", [id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    money::nonnegative(totals.0)?;
    money::nonnegative(totals.1)?;
    money::nonnegative(totals.2)?;
    connection.execute("UPDATE documents SET total_ht=?,total_tax=?,total_ttc=? WHERE id=?", params![totals.0, totals.1, totals.2, id])?;
    Ok(())
}

fn references(connection: &Connection, input: &DocumentInput) -> Result<()> {
    common::kind(&input.kind)?;
    common::date(&input.date)?;
    money::rate(input.discount)?;
    if input.lines.is_empty() || input.lines.len() > 1000 || input.note.as_ref().is_some_and(|note| note.len() > 10_000) { return Err(AppError::invalid("errors.invalid")); }
    connection.query_row("SELECT id FROM price_levels WHERE id=?", [input.price_level_id], |row| row.get::<_, i64>(0))?;
    if let Some(id) = input.customer_id {
        let active: bool = connection.query_row("SELECT active FROM customers WHERE id=?", [id], |row| row.get(0))?;
        if !active { return Err(AppError::conflict("errors.inactiveCustomer")); }
    }
    Ok(())
}

pub fn save(connection: &Connection, input: DocumentInput, user: &Session, allow_ticket: bool, session_id: Option<i64>) -> Result<i64> {
    references(connection, &input)?;
    if input.kind == "ticket" && !allow_ticket { return Err(AppError::invalid("errors.useCheckout")); }
    if let Some(id) = input.id {
        let old = get(connection, id)?;
        if old.status != "draft" { return Err(AppError::conflict("errors.documentImmutable")); }
        if old.kind != input.kind { return Err(AppError::invalid("errors.invalidKind")); }
        let source: Option<i64> = connection.query_row("SELECT source_document_id FROM documents WHERE id=?", [id], |row| row.get(0))?;
        if source.is_some() { return save_linked(connection, input, old); }
    }
    let mut lines = Vec::new();
    let mut totals = Vec::new();
    let mut taxes = Vec::new();
    for input_line in &input.lines {
        let product = super::catalog::product(connection, input_line.product_id)?;
        if !product.active { return Err(AppError::conflict("errors.inactiveProduct")); }
        if input_line.tax_rate.is_some_and(|tax| tax != product.tax_rate) { return Err(AppError::invalid("errors.invalidTax")); }
        let tax = product.tax_rate;
        let detail = input_line.detail.as_deref().unwrap_or("").trim().to_string();
        if detail.len() > 300 || detail.contains('\0') { return Err(AppError::invalid("errors.invalid")); }
        let total = money::measured_totals(input_line.unit_price, input_line.qty, input_line.measure, tax, input_line.discount)?;
        taxes.push(tax);
        totals.push(total);
        lines.push(DocumentLine { id: 0, product_id: product.id, sku: product.sku, name: product.name, unit: product.unit, qty: input_line.qty, unit_price: input_line.unit_price, tax_rate: tax, discount: input_line.discount, total_ht: 0, total_tax: 0, total_ttc: 0, measure: input_line.measure, detail });
    }
    let total = money::allocate_discount(&mut totals, &taxes, input.discount)?;
    let id = if let Some(id) = input.id {
        connection.execute("DELETE FROM document_lines WHERE document_id=?", [id])?;
        connection.execute("UPDATE documents SET date=?,customer_id=?,price_level_id=?,discount=?,total_ht=?,total_tax=?,total_ttc=?,note=? WHERE id=?", params![input.date, input.customer_id, input.price_level_id, input.discount, total.ht, total.tax, total.ttc, input.note.unwrap_or_default(), id])?;
        id
    } else {
        connection.execute("INSERT INTO documents(kind,date,customer_id,price_level_id,discount,total_ht,total_tax,total_ttc,note,user_id,session_id,created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)", params![input.kind, input.date, input.customer_id, input.price_level_id, input.discount, total.ht, total.tax, total.ttc, input.note.unwrap_or_default(), user.user_id, session_id, common::now()])?;
        connection.last_insert_rowid()
    };
    for (mut line, total) in lines.into_iter().zip(totals) {
        line.total_ht = total.ht; line.total_tax = total.tax; line.total_ttc = total.ttc;
        insert_line(connection, id, &line, None, None)?;
    }
    Ok(id)
}

fn save_linked(connection: &Connection, input: DocumentInput, old: Document) -> Result<i64> {
    if input.customer_id != old.customer_id || input.price_level_id != old.price_level_id || input.discount != old.discount {
        return Err(AppError::conflict("errors.linkedDocumentImmutable"));
    }
    if old.kind == "invoice" {
        let equal = old.lines.len() == input.lines.len() && old.lines.iter().zip(&input.lines).all(|(old, new)| old.product_id == new.product_id && old.qty == new.qty && old.measure == new.measure && old.unit_price == new.unit_price && old.discount == new.discount && new.tax_rate.unwrap_or(old.tax_rate) == old.tax_rate);
        if !equal { return Err(AppError::conflict("errors.linkedDocumentImmutable")); }
    } else if old.kind == "credit" {
        let mut roots = Vec::new();
        let mut products = HashSet::new();
        for line in &input.lines {
            if !products.insert(line.product_id) { return Err(AppError::invalid("errors.ambiguousCreditLine")); }
            let matches: Vec<_> = old.lines.iter().filter(|old| old.product_id == line.product_id).collect();
            if matches.len() != 1 { return Err(AppError::invalid("errors.ambiguousCreditLine")); }
            let old_line = matches[0];
            if line.unit_price != old_line.unit_price || line.discount != old_line.discount || line.tax_rate.unwrap_or(old_line.tax_rate) != old_line.tax_rate { return Err(AppError::conflict("errors.linkedDocumentImmutable")); }
            let root: i64 = connection.query_row("SELECT source_line_id FROM document_lines WHERE id=?", [old_line.id], |row| row.get(0))?;
            roots.push((root, credit_line(connection, root, line.qty)?));
        }
        connection.execute("DELETE FROM document_lines WHERE document_id=?", [old.id])?;
        for (root, line) in roots { insert_line(connection, old.id, &line, Some(root), None)?; }
        save_totals(connection, old.id)?;
    } else { return Err(AppError::conflict("errors.linkedDocumentImmutable")); }
    connection.execute("UPDATE documents SET date=?,note=? WHERE id=?", params![input.date, input.note.unwrap_or_default(), old.id])?;
    Ok(old.id)
}

pub fn returned_qty(connection: &Connection, root_line: i64) -> Result<i64> {
    let qty: i64 = connection.query_row("SELECT COALESCE(SUM(l.qty),0) FROM document_lines l JOIN documents d ON d.id=l.document_id WHERE l.source_line_id=? AND d.kind='credit' AND d.status='validated'", [root_line], |row| row.get(0))?;
    money::nonnegative(qty)
}

pub fn credit_line(connection: &Connection, root_line: i64, qty: i64) -> Result<DocumentLine> {
    money::positive(qty)?;
    let mut original = connection.query_row("SELECT id,product_id,sku,name,unit,qty,unit_price,tax_rate,discount,total_ht,total_tax,total_ttc,detail,measure FROM document_lines WHERE id=?", [root_line], read_line)?;
    let (kind, status): (String, String) = connection.query_row("SELECT d.kind,d.status FROM documents d JOIN document_lines l ON l.document_id=d.id WHERE l.id=?", [root_line], |row| Ok((row.get(0)?, row.get(1)?)))?;
    if !["ticket", "invoice", "delivery"].contains(&kind.as_str()) || status != "validated" { return Err(AppError::conflict("errors.invalidCreditSource")); }
    if original.measure > 0 && qty % 1000 != 0 { return Err(AppError::invalid("errors.invalidQuantity")); }
    let returned = returned_qty(connection, root_line)?;
    let cumulative = money::add(returned, qty)?;
    if cumulative > original.qty { return Err(AppError::conflict("errors.refundLimit")); }
    let (previous_ttc, previous_ht): (i64, i64) = connection.query_row("SELECT COALESCE(SUM(l.total_ttc),0),COALESCE(SUM(l.total_ht),0) FROM document_lines l JOIN documents d ON d.id=l.document_id WHERE l.source_line_id=? AND d.kind='credit' AND d.status='validated'", [root_line], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let cumulative_ttc = money::integer(money::round_div(original.total_ttc as i128 * cumulative as i128, original.qty as i128)?)?;
    let cumulative_ht = if original.total_ttc == 0 { 0 } else { money::integer(money::round_div(original.total_ht as i128 * cumulative_ttc as i128, original.total_ttc as i128)?)? };
    original.qty = qty;
    original.total_ttc = cumulative_ttc - previous_ttc;
    original.total_ht = cumulative_ht - previous_ht;
    original.total_tax = original.total_ttc - original.total_ht;
    money::nonnegative(original.total_ttc)?;
    money::nonnegative(original.total_ht)?;
    money::nonnegative(original.total_tax)?;
    Ok(original)
}

pub fn make_credit(connection: &Connection, source_id: i64, selections: &[(i64, i64)], user: &Session, session_id: Option<i64>) -> Result<i64> {
    let source = get(connection, source_id)?;
    if source.status != "validated" || !["ticket", "invoice"].contains(&source.kind.as_str()) { return Err(AppError::conflict("errors.invalidCreditSource")); }
    if selections.is_empty() || selections.len() > 1000 { return Err(AppError::invalid("errors.invalid")); }
    let mut roots = HashSet::new();
    let mut lines = Vec::new();
    for (line_id, qty) in selections {
        if !source.lines.iter().any(|line| line.id == *line_id) { return Err(AppError::invalid("errors.invalidCreditSource")); }
        let root: i64 = connection.query_row("SELECT COALESCE(origin_line_id,id) FROM document_lines WHERE id=?", [line_id], |row| row.get(0))?;
        if !roots.insert(root) { return Err(AppError::invalid("errors.duplicateLine")); }
        lines.push((root, credit_line(connection, root, *qty)?));
    }
    connection.execute("INSERT INTO documents(kind,date,customer_id,price_level_id,discount,total_ht,total_tax,total_ttc,source_document_id,payment_owner_id,user_id,session_id,created_at) VALUES('credit',?,?,?,?,0,0,0,?,?,?,?,?)", params![common::today(), source.customer_id, source.price_level_id, source.discount, source_id, owner(connection, source_id)?, user.user_id, session_id, common::now()])?;
    let id = connection.last_insert_rowid();
    for (root, line) in lines { insert_line(connection, id, &line, Some(root), None)?; }
    save_totals(connection, id)?;
    Ok(id)
}

pub fn validate(connection: &Connection, id: i64, user: &Session) -> Result<String> {
    let mut document = get(connection, id)?;
    if document.status != "draft" { return Err(AppError::conflict("errors.documentImmutable")); }
    if document.lines.is_empty() { return Err(AppError::invalid("errors.emptyDocument")); }
    let source: Option<i64> = connection.query_row("SELECT source_document_id FROM documents WHERE id=?", [id], |row| row.get(0))?;
    if let Some(source) = source {
        let status: String = connection.query_row("SELECT status FROM documents WHERE id=?", [source], |row| row.get(0))?;
        if status != "validated" { return Err(AppError::conflict("errors.invalidCreditSource")); }
    }
    if document.kind == "credit" && source.is_some() {
        let mut roots = HashSet::new();
        for line in &document.lines {
            let root: i64 = connection.query_row("SELECT source_line_id FROM document_lines WHERE id=?", [line.id], |row| row.get(0))?;
            if !roots.insert(root) { return Err(AppError::invalid("errors.duplicateLine")); }
            let recalculated = credit_line(connection, root, line.qty)?;
            connection.execute("UPDATE document_lines SET total_ht=?,total_tax=?,total_ttc=? WHERE id=?", params![recalculated.total_ht, recalculated.total_tax, recalculated.total_ttc, line.id])?;
        }
        save_totals(connection, id)?;
        document = get(connection, id)?;
    }
    let (sign, movement) = match document.kind.as_str() {
        "invoice" if source.is_some() => (0, "sale"),
        "ticket" | "invoice" | "delivery" => (-1, "sale"),
        "credit" => (1, "return"),
        "receipt" => (1, "receipt"),
        _ => return Err(AppError::invalid("errors.invalidKind")),
    };
    for line in &document.lines {
        if sign < 0 {
            let active: bool = connection.query_row("SELECT active FROM products WHERE id=?", [line.product_id], |row| row.get(0))?;
            if !active { return Err(AppError::conflict("errors.inactiveProduct")); }
        }
        if sign != 0 { super::stock::movement(connection, line.product_id, sign * money::billed(line.qty, line.measure)?, movement, Some(id), "", user.user_id)?; }
        if document.kind == "receipt" { connection.execute("UPDATE products SET cost=? WHERE id=?", params![line.unit_price, line.product_id])?; }
    }
    let number = numbering::next(connection, &document.kind, &document.date)?;
    connection.execute("UPDATE documents SET status='validated',number=?,validated_at=? WHERE id=?", params![number, common::now(), id])?;
    Ok(number)
}

fn cancel(connection: &Connection, id: i64, reason: &str, user: &Session) -> Result<Value> {
    common::text(reason, 2000)?;
    let document = get(connection, id)?;
    if document.status != "validated" { return Err(AppError::conflict("errors.documentImmutable")); }
    let children: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM documents WHERE source_document_id=? AND status!='cancelled')", [id], |row| row.get(0))?;
    if children { return Err(AppError::conflict("errors.documentHasDependents")); }
    let has_payments: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM payments WHERE document_id=?)", [id], |row| row.get(0))?;
    if has_payments { return Err(AppError::conflict("errors.documentHasPayments")); }
    if document.kind == "credit" {
        let later: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM document_lines own JOIN document_lines later ON later.source_line_id=own.source_line_id JOIN documents d ON d.id=later.document_id JOIN stock_movements movement ON movement.document_id=d.id AND movement.kind='return' WHERE own.document_id=?1 AND d.kind='credit' AND d.status='validated' AND movement.id>(SELECT MAX(id) FROM stock_movements WHERE document_id=?1 AND kind='return'))", [id], |row| row.get(0))?;
        if later { return Err(AppError::conflict("errors.laterCreditsExist")); }
    }
    let mut statement = connection.prepare("SELECT product_id,qty FROM stock_movements WHERE document_id=? AND kind!='cancel' ORDER BY id")?;
    let movements = statement.query_map([id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (product_id, qty) in movements { super::stock::movement(connection, product_id, -qty, "cancel", Some(id), reason, user.user_id)?; }
    connection.execute("UPDATE documents SET status='cancelled',cancelled_at=?,cancel_reason=? WHERE id=?", params![common::now(), reason, id])?;
    Ok(Value::Null)
}

fn convert(connection: &Connection, id: i64, to: &str, user: &Session) -> Result<i64> {
    let source = get(connection, id)?;
    if source.status != "validated" { return Err(AppError::conflict("errors.documentImmutable")); }
    if to == "credit" && ["ticket", "invoice"].contains(&source.kind.as_str()) {
        let mut selections = Vec::new();
        for line in &source.lines {
            let root: i64 = connection.query_row("SELECT COALESCE(origin_line_id,id) FROM document_lines WHERE id=?", [line.id], |row| row.get(0))?;
            let remaining = line.qty - returned_qty(connection, root)?;
            if remaining > 0 { selections.push((line.id, remaining)); }
        }
        if selections.is_empty() { return Err(AppError::conflict("errors.refundLimit")); }
        return make_credit(connection, id, &selections, user, None);
    }
    if to != "invoice" || !["ticket", "delivery"].contains(&source.kind.as_str()) { return Err(AppError::invalid("errors.invalidConversion")); }
    connection.execute("INSERT INTO documents(kind,date,customer_id,price_level_id,discount,total_ht,total_tax,total_ttc,note,source_document_id,payment_owner_id,user_id,created_at) VALUES('invoice',?,?,?,?,?,?,?,?,?,?,?,?)", params![common::today(), source.customer_id, source.price_level_id, source.discount, source.total_ht, source.total_tax, source.total_ttc, source.note, id, owner(connection, id)?, user.user_id, common::now()])?;
    let converted = connection.last_insert_rowid();
    for line in &source.lines { insert_line(connection, converted, line, None, Some(line.id))?; }
    Ok(converted)
}

pub fn record_payment(connection: &Connection, document_id: i64, method: &str, amount: i64, session_id: Option<i64>, user: &Session) -> Result<i64> {
    common::method(method)?;
    money::positive(amount)?;
    let document = get(connection, document_id)?;
    if document.status != "validated" || document.kind == "receipt" { return Err(AppError::conflict("errors.invalidPaymentDocument")); }
    let session_id = super::registers::drawer(connection, session_id, user)?;
    let owner_id = owner(connection, document_id)?;
    let signed = if document.kind == "credit" {
        if owner_id == document_id || money::add(document.paid, amount)? > document.total_ttc || paid(connection, owner_id)? < amount { return Err(AppError::conflict("errors.refundLimit")); }
        if method == "cash" { if let Some(session_id) = session_id { super::registers::cash_available(connection, session_id, amount)?; } }
        -amount
    } else {
        let credits: i64 = connection.query_row("SELECT COALESCE(SUM(total_ttc),0) FROM documents WHERE payment_owner_id=? AND kind='credit' AND status='validated'", [owner_id], |row| row.get(0))?;
        let total: i64 = connection.query_row("SELECT total_ttc FROM documents WHERE id=?", [owner_id], |row| row.get(0))?;
        if money::add(paid(connection, owner_id)?, amount)? > money::integer(total as i128 - credits as i128)? { return Err(AppError::conflict("errors.paymentLimit")); }
        if method == "cash" { if let Some(session_id) = session_id { money::add(super::registers::expected(connection, session_id)?, amount)?; } }
        amount
    };
    connection.execute("INSERT INTO payments(document_id,session_id,method,amount,user_id,created_at) VALUES(?,?,?,?,?,?)", params![document_id, session_id, method, signed, user.user_id, common::now()])?;
    paid(connection, document_id)
}

pub fn handle(connection: &Connection, command: &str, payload: &Value, user: &Session) -> Result<Value> {
    match command {
        "get_document" => common::encode(get(connection, common::id(payload)?)?),
        "save_document" => Ok(json!({ "id": save(connection, common::decode(payload)?, user, false, None)? })),
        "delete_draft" => {
            let id = common::id(payload)?;
            let status: String = connection.query_row("SELECT status FROM documents WHERE id=?", [id], |row| row.get(0))?;
            if status != "draft" { return Err(AppError::conflict("errors.documentImmutable")); }
            connection.execute("DELETE FROM documents WHERE id=?", [id])?;
            Ok(Value::Null)
        }
        "validate_document" => Ok(json!({ "number": validate(connection, common::id(payload)?, user)? })),
        "cancel_document" => {
            #[derive(Deserialize)] struct Input { id: i64, reason: String }
            let input: Input = common::decode(payload)?;
            cancel(connection, input.id, &input.reason, user)
        }
        "convert_document" => {
            #[derive(Deserialize)] struct Input { id: i64, to: String }
            let input: Input = common::decode(payload)?;
            Ok(json!({ "id": convert(connection, input.id, &input.to, user)? }))
        }
        "add_payment" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { document_id: i64, method: String, amount: i64, session_id: Option<i64> }
            let input: Input = common::decode(payload)?;
            Ok(json!({ "paid": record_payment(connection, input.document_id, &input.method, input.amount, input.session_id, user)? }))
        }
        "document_print_data" => {
            let document = get(connection, common::id(payload)?)?;
            let mut customer = document.customer_id.map(|id| super::customers::get(connection, id)).transpose()?;
            // The customer's account balance ("solde"), printed by templates that ask for it.
            if let (Some(customer), Some(id)) = (customer.as_mut(), document.customer_id) { customer["balance"] = json!(super::insights::customer_balance(connection, id)?); }
            common::encode(PrintData { document, company: super::settings::get(connection)?, customer })
        }
        "list_documents" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { kind: Option<String>, status: Option<String>, from: Option<String>, to: Option<String>, customer_id: Option<i64>, #[serde(flatten)] page: common::Page }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            common::period(&input.from, &input.to)?;
            if let Some(kind) = &input.kind { common::kind(kind)?; }
            if input.status.as_ref().is_some_and(|status| !["draft", "validated", "cancelled"].contains(&status.as_str())) { return Err(AppError::invalid("errors.invalid")); }
            let query = format!("%{}%", input.page.query);
            let filter = "FROM documents d LEFT JOIN customers c ON c.id=d.customer_id WHERE (?1 IS NULL OR d.kind=?1) AND (?2 IS NULL OR d.status=?2) AND (?3 IS NULL OR d.date>=?3) AND (?4 IS NULL OR d.date<=?4) AND (?5 IS NULL OR d.customer_id=?5) AND (COALESCE(d.number,'') LIKE ?6 OR COALESCE(c.name,'') LIKE ?6 OR d.note LIKE ?6)";
            let (total, sum): (i64, i64) = connection.query_row(&format!("SELECT COUNT(*),COALESCE(SUM(d.total_ttc),0) {filter}"), params![input.kind, input.status, input.from, input.to, input.customer_id, query], |row| Ok((row.get(0)?, row.get(1)?)))?;
            money::integer(sum as i128)?;
            let mut rows = common::rows(connection, &format!("SELECT d.id,d.kind,d.status,d.number,d.date,d.customer_id AS customerId,c.name AS customerName,d.price_level_id AS priceLevelId,d.discount,d.total_ht AS totalHt,d.total_tax AS totalTax,d.total_ttc AS totalTtc,d.user_id AS userId,d.source_document_id AS sourceDocumentId {filter} ORDER BY d.date DESC,d.id DESC LIMIT ?7 OFFSET ?8"), params![input.kind, input.status, input.from, input.to, input.customer_id, query, input.page.limit, input.page.offset])?;
            for row in &mut rows { row["paid"] = json!(paid(connection, row["id"].as_i64().ok_or_else(AppError::internal)?)?); }
            Ok(json!({ "rows": rows, "total": total, "sumTtc": sum }))
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}