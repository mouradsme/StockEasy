//! Suppliers, purchase orders ("bons d'achat"), receiving goods and paying suppliers.
use crate::{common, error::{AppError, Result}, models::Session, money, numbering, permissions};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

const THRESHOLD: &str = "CASE WHEN p.min_stock>0 THEN p.min_stock ELSE (SELECT CAST(value AS INTEGER) FROM settings WHERE key='stock.lowThreshold') END";
const OWED: &str = "((SELECT COALESCE(SUM(pu.total),0) FROM purchases pu WHERE pu.supplier_id=s.id AND pu.status='received') - (SELECT COALESCE(SUM(sp.amount),0) FROM supplier_payments sp WHERE sp.supplier_id=s.id))";
const ON_ORDER: &str = "(SELECT COALESCE(SUM(l.qty),0) FROM purchase_lines l JOIN purchases pu ON pu.id=l.purchase_id WHERE l.product_id=p.id AND pu.status IN ('draft','ordered'))";

fn flag(row: &mut Value, key: &str) { row[key] = json!(row[key] == 1); }

fn optional_text(value: &str, max: usize) -> Result<()> {
    if value.len() > max || value.contains('\0') { return Err(AppError::invalid("errors.invalid")); }
    Ok(())
}

fn supplier(connection: &Connection, id: i64) -> Result<Value> {
    let mut rows = common::rows(connection, &format!("SELECT s.id,s.name,s.phone,s.address,s.nif,s.rc,s.note,s.active,{OWED} AS owed FROM suppliers s WHERE s.id=?"), [id])?;
    let mut row = rows.pop().ok_or_else(AppError::missing)?;
    flag(&mut row, "active");
    Ok(row)
}

fn purchase(connection: &Connection, id: i64) -> Result<Value> {
    let mut rows = common::rows(connection, "SELECT p.id,p.number,p.supplier_id AS supplierId,s.name AS supplierName,s.phone AS supplierPhone,s.address AS supplierAddress,p.status,p.date,p.total,p.note,p.created_at AS createdAt,p.ordered_at AS orderedAt,p.received_at AS receivedAt,p.cancelled_at AS cancelledAt,(SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=p.id) AS paid FROM purchases p JOIN suppliers s ON s.id=p.supplier_id WHERE p.id=?", [id])?;
    let mut row = rows.pop().ok_or_else(AppError::missing)?;
    row["lines"] = json!(common::rows(connection, "SELECT l.id,l.product_id AS productId,pr.sku,l.name,l.unit,l.qty,l.unit_cost AS unitCost,l.total,pr.stock_qty AS stockQty FROM purchase_lines l JOIN products pr ON pr.id=l.product_id WHERE l.purchase_id=? ORDER BY l.id", [id])?);
    row["payments"] = json!(common::rows(connection, "SELECT id,amount,method,note,created_at AS createdAt FROM supplier_payments WHERE purchase_id=? ORDER BY id", [id])?);
    Ok(row)
}

fn status(connection: &Connection, id: i64) -> Result<(String, i64, Option<String>, i64)> {
    Ok(connection.query_row("SELECT status,supplier_id,number,total FROM purchases WHERE id=?", [id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?)
}

fn paid(connection: &Connection, id: i64) -> Result<i64> {
    Ok(connection.query_row("SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=?", [id], |row| row.get(0))?)
}

fn number(connection: &Connection, id: i64) -> Result<String> {
    let (_, _, existing, _) = status(connection, id)?;
    if let Some(existing) = existing { return Ok(existing); }
    let value = numbering::sequence(connection, "purchase", &common::today())?;
    connection.execute("UPDATE purchases SET number=? WHERE id=?", params![value, id])?;
    Ok(value)
}

/// Takes cash out of an open register session for a supplier payment.
/// Returns the session the cash really left (today's automatic one when the till runs by itself).
fn cash_out(connection: &Connection, session_id: Option<i64>, method: &str, amount: i64, reason: &str, user: &Session) -> Result<Option<i64>> {
    let Some(session_id) = session_id else { return Ok(None) };
    if method != "cash" { return Err(AppError::invalid("errors.invalid")); }
    let session_id = super::registers::resolve(connection, session_id, user)?;
    super::registers::cash_available(connection, session_id, amount)?;
    connection.execute("INSERT INTO cash_movements(session_id,kind,amount,reason,user_id,created_at) VALUES(?,'out',?,?,?,?)", params![session_id, amount, reason, user.user_id, common::now()])?;
    Ok(Some(session_id))
}

fn insert_payment(connection: &Connection, purchase_id: i64, amount: i64, method: &str, note: &str, session_id: Option<i64>, user: &Session) -> Result<()> {
    let (state, supplier_id, _, total) = status(connection, purchase_id)?;
    if state != "received" { return Err(AppError::conflict("errors.purchaseNotReceived")); }
    if amount > total - paid(connection, purchase_id)? { return Err(AppError::conflict("errors.overpayment")); }
    connection.execute("INSERT INTO supplier_payments(supplier_id,purchase_id,amount,method,note,session_id,user_id,created_at) VALUES(?,?,?,?,?,?,?,?)", params![supplier_id, purchase_id, amount, method, note, session_id, user.user_id, common::now()])?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaymentInput { amount: i64, method: String, #[serde(default)] note: String, session_id: Option<i64> }

fn check_payment(payment: &PaymentInput) -> Result<()> {
    common::method(&payment.method)?;
    money::positive(payment.amount)?;
    optional_text(&payment.note, 2000)
}

fn save_purchase(connection: &Connection, payload: &Value, user: &Session) -> Result<Value> {
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Line { product_id: i64, qty: i64, unit_cost: i64 }
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Input { id: Option<i64>, supplier_id: i64, date: String, #[serde(default)] note: String, lines: Vec<Line> }
    let input: Input = common::decode(payload)?;
    common::date(&input.date)?;
    optional_text(&input.note, 10_000)?;
    if input.lines.is_empty() { return Err(AppError::invalid("errors.emptyDocument")); }
    if input.lines.len() > 1000 { return Err(AppError::invalid("errors.invalid")); }
    let active: bool = connection.query_row("SELECT active FROM suppliers WHERE id=?", [input.supplier_id], |row| row.get(0))?;
    if !active { return Err(AppError::conflict("errors.inactiveSupplier")); }
    if let Some(id) = input.id {
        let (state, _, _, _) = status(connection, id)?;
        if state != "draft" && state != "ordered" { return Err(AppError::conflict("errors.documentImmutable")); }
    }
    let mut seen = std::collections::HashSet::new();
    let mut lines = Vec::new();
    let mut total = 0;
    for line in &input.lines {
        if !seen.insert(line.product_id) { return Err(AppError::invalid("errors.duplicateLine")); }
        money::positive(line.qty)?;
        money::nonnegative(line.unit_cost)?;
        let product = super::catalog::product(connection, line.product_id)?;
        if !product.active { return Err(AppError::conflict("errors.inactiveProduct")); }
        let line_total = money::integer(money::round_div(line.unit_cost as i128 * line.qty as i128, 1000)?)?;
        total = money::add(total, line_total)?;
        lines.push((product, line.qty, line.unit_cost, line_total));
    }
    let id = if let Some(id) = input.id {
        connection.execute("UPDATE purchases SET supplier_id=?,date=?,note=?,total=? WHERE id=?", params![input.supplier_id, input.date, input.note, total, id])?;
        connection.execute("DELETE FROM purchase_lines WHERE purchase_id=?", [id])?;
        id
    } else {
        connection.execute("INSERT INTO purchases(supplier_id,date,note,total,user_id,created_at) VALUES(?,?,?,?,?,?)", params![input.supplier_id, input.date, input.note, total, user.user_id, common::now()])?;
        connection.last_insert_rowid()
    };
    for (product, qty, unit_cost, line_total) in lines {
        connection.execute("INSERT INTO purchase_lines(purchase_id,product_id,name,unit,qty,unit_cost,total) VALUES(?,?,?,?,?,?,?)", params![id, product.id, product.name, product.unit, qty, unit_cost, line_total])?;
    }
    Ok(json!({ "id": id }))
}

fn receive(connection: &Connection, payload: &Value, user: &Session) -> Result<Value> {
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Input { id: i64, payment: Option<PaymentInput> }
    let input: Input = common::decode(payload)?;
    let (state, supplier_id, _, _) = status(connection, input.id)?;
    if state != "draft" && state != "ordered" { return Err(AppError::conflict("errors.documentImmutable")); }
    if let Some(payment) = &input.payment { permissions::require(user, "supply.pay")?; check_payment(payment)?; }
    let number = number(connection, input.id)?;
    let mut statement = connection.prepare("SELECT product_id,qty,unit_cost FROM purchase_lines WHERE purchase_id=? ORDER BY id")?;
    let lines = statement.query_map([input.id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    if lines.is_empty() { return Err(AppError::invalid("errors.emptyDocument")); }
    for (product_id, qty, unit_cost) in &lines {
        super::stock::movement(connection, *product_id, *qty, "receipt", None, &number, user.user_id)?;
        connection.execute("UPDATE stock_movements SET purchase_id=?1 WHERE id=(SELECT MAX(id) FROM stock_movements WHERE product_id=?2)", params![input.id, product_id])?;
        connection.execute("UPDATE products SET cost=CASE WHEN ?1>0 THEN ?1 ELSE cost END, supplier_id=COALESCE(supplier_id,?2) WHERE id=?3", params![unit_cost, supplier_id, product_id])?;
    }
    connection.execute("UPDATE purchases SET status='received',received_at=? WHERE id=?", params![common::now(), input.id])?;
    if let Some(payment) = input.payment {
        let name: String = connection.query_row("SELECT name FROM suppliers WHERE id=?", [supplier_id], |row| row.get(0))?;
        let session_id = cash_out(connection, payment.session_id, &payment.method, payment.amount, &format!("{number} — {name}"), user)?;
        insert_payment(connection, input.id, payment.amount, &payment.method, &payment.note, session_id, user)?;
    }
    Ok(json!({ "id": input.id, "number": number, "products": lines.len() }))
}

fn pay(connection: &Connection, payload: &Value, user: &Session) -> Result<Value> {
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Input { supplier_id: i64, purchase_id: Option<i64>, #[serde(flatten)] payment: PaymentInput }
    let input: Input = common::decode(payload)?;
    check_payment(&input.payment)?;
    let name: String = connection.query_row("SELECT name FROM suppliers WHERE id=?", [input.supplier_id], |row| row.get(0))?;
    let PaymentInput { amount, method, note, session_id } = input.payment;
    if let Some(purchase_id) = input.purchase_id {
        let (_, supplier_id, number, _) = status(connection, purchase_id)?;
        if supplier_id != input.supplier_id { return Err(AppError::invalid("errors.invalid")); }
        let session_id = cash_out(connection, session_id, &method, amount, &format!("{} — {name}", number.unwrap_or_default()), user)?;
        insert_payment(connection, purchase_id, amount, &method, &note, session_id, user)?;
        return Ok(json!({ "id": purchase_id }));
    }
    // Without a specific bon, the payment settles the oldest unpaid bons first.
    let mut statement = connection.prepare("SELECT p.id,p.total-(SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=p.id) FROM purchases p WHERE p.supplier_id=? AND p.status='received' ORDER BY p.received_at,p.id")?;
    let open = statement.query_map([input.supplier_id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let owed = open.iter().try_fold(0, |sum, (_, remaining)| money::add(sum, (*remaining).max(0)))?;
    if amount > owed { return Err(AppError::conflict("errors.overpayment")); }
    let session_id = cash_out(connection, session_id, &method, amount, &name, user)?;
    let mut left = amount;
    for (purchase_id, remaining) in open {
        if left == 0 { break; }
        if remaining <= 0 { continue; }
        let part = left.min(remaining);
        insert_payment(connection, purchase_id, part, &method, &note, session_id, user)?;
        left -= part;
    }
    Ok(json!({ "id": input.supplier_id }))
}

fn cancel(connection: &Connection, id: i64, user: &Session) -> Result<Value> {
    let (state, _, number, _) = status(connection, id)?;
    match state.as_str() {
        "draft" | "ordered" => {}
        "received" => {
            if paid(connection, id)? > 0 { return Err(AppError::conflict("errors.purchaseHasPayments")); }
            let reason = number.unwrap_or_default();
            let mut statement = connection.prepare("SELECT product_id,qty FROM purchase_lines WHERE purchase_id=? ORDER BY id")?;
            let lines = statement.query_map([id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for (product_id, qty) in lines {
                super::stock::movement(connection, product_id, -qty, "cancel", None, &reason, user.user_id)?;
                connection.execute("UPDATE stock_movements SET purchase_id=?1 WHERE id=(SELECT MAX(id) FROM stock_movements WHERE product_id=?2)", params![id, product_id])?;
            }
        }
        _ => return Err(AppError::conflict("errors.documentImmutable")),
    }
    connection.execute("UPDATE purchases SET status='cancelled',cancelled_at=? WHERE id=?", params![common::now(), id])?;
    Ok(json!({ "id": id }))
}

pub fn handle(connection: &Connection, command: &str, payload: &Value, user: &Session) -> Result<Value> {
    match command {
        "list_suppliers" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { #[serde(flatten)] page: common::Page, #[serde(default)] include_inactive: bool }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            let query = format!("%{}%", input.page.query);
            let filter = "FROM suppliers s WHERE (?2=1 OR s.active=1) AND (s.name LIKE ?1 OR s.phone LIKE ?1)";
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![query, input.include_inactive], |row| row.get(0))?;
            let mut rows = common::rows(connection, &format!("SELECT s.id,s.name,s.phone,s.address,s.nif,s.rc,s.note,s.active,{OWED} AS owed,(SELECT COUNT(*) FROM products p WHERE p.supplier_id=s.id AND p.active=1) AS products,(SELECT MAX(date) FROM purchases pu WHERE pu.supplier_id=s.id AND pu.status!='cancelled') AS lastPurchase {filter} ORDER BY s.active DESC,s.name,s.id LIMIT ?3 OFFSET ?4"), params![query, input.include_inactive, input.page.limit, input.page.offset])?;
            for row in &mut rows { flag(row, "active"); }
            Ok(json!({ "rows": rows, "total": total }))
        }
        "get_supplier" => {
            let id = common::id(payload)?;
            let mut row = supplier(connection, id)?;
            row["purchases"] = json!(common::rows(connection, "SELECT p.id,p.number,p.status,p.date,p.total,(SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=p.id) AS paid,p.received_at AS receivedAt FROM purchases p WHERE p.supplier_id=? ORDER BY p.id DESC LIMIT 200", [id])?);
            row["products"] = json!(common::rows(connection, &format!("SELECT p.id,p.sku,p.name,p.unit,p.cost,p.stock_qty AS stockQty,{THRESHOLD} AS threshold FROM products p WHERE p.supplier_id=? AND p.active=1 ORDER BY p.name"), [id])?);
            row["payments"] = json!(common::rows(connection, "SELECT sp.id,sp.amount,sp.method,sp.note,sp.created_at AS createdAt,p.number FROM supplier_payments sp JOIN purchases p ON p.id=sp.purchase_id WHERE sp.supplier_id=? ORDER BY sp.id DESC LIMIT 200", [id])?);
            Ok(row)
        }
        "save_supplier" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { id: Option<i64>, name: String, #[serde(default)] phone: String, #[serde(default)] address: String, #[serde(default)] nif: String, #[serde(default)] rc: String, #[serde(default)] note: String, active: Option<bool> }
            let input: Input = common::decode(payload)?;
            common::text(&input.name, 300)?;
            for value in [&input.phone, &input.address, &input.nif, &input.rc, &input.note] { optional_text(value, 2000)?; }
            let active = input.active.unwrap_or(true);
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE suppliers SET name=?,phone=?,address=?,nif=?,rc=?,note=?,active=? WHERE id=?", params![input.name.trim(), input.phone.trim(), input.address, input.nif, input.rc, input.note, active, id])?)?; id
            } else {
                connection.execute("INSERT INTO suppliers(name,phone,address,nif,rc,note,active) VALUES(?,?,?,?,?,?,?)", params![input.name.trim(), input.phone.trim(), input.address, input.nif, input.rc, input.note, active])?;
                connection.last_insert_rowid()
            };
            Ok(json!({ "id": id }))
        }
        "list_purchases" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { #[serde(flatten)] page: common::Page, status: Option<String>, supplier_id: Option<i64> }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            if input.status.as_deref().is_some_and(|value| !["draft", "ordered", "received", "cancelled", "open", "unpaid"].contains(&value)) { return Err(AppError::invalid("errors.invalid")); }
            let query = format!("%{}%", input.page.query);
            let filter = "FROM purchases p JOIN suppliers s ON s.id=p.supplier_id WHERE (COALESCE(p.number,'') LIKE ?1 OR s.name LIKE ?1) AND (?2 IS NULL OR p.supplier_id=?2) AND (?3 IS NULL OR p.status=?3 OR (?3='open' AND p.status IN ('draft','ordered')) OR (?3='unpaid' AND p.status='received' AND p.total>(SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=p.id)))";
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![query, input.supplier_id, input.status], |row| row.get(0))?;
            let rows = common::rows(connection, &format!("SELECT p.id,p.number,p.supplier_id AS supplierId,s.name AS supplierName,p.status,p.date,p.total,(SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=p.id) AS paid,(SELECT COUNT(*) FROM purchase_lines WHERE purchase_id=p.id) AS lineCount,p.received_at AS receivedAt {filter} ORDER BY CASE p.status WHEN 'ordered' THEN 0 WHEN 'draft' THEN 1 ELSE 2 END,p.id DESC LIMIT ?4 OFFSET ?5"), params![query, input.supplier_id, input.status, input.page.limit, input.page.offset])?;
            let counts: (i64, i64, i64) = connection.query_row("SELECT COALESCE(SUM(status IN ('draft','ordered')),0),COALESCE(SUM(status='received' AND total>(SELECT COALESCE(SUM(amount),0) FROM supplier_payments WHERE purchase_id=purchases.id)),0),(SELECT COALESCE(SUM(total),0) FROM purchases WHERE status='received')-(SELECT COALESCE(SUM(amount),0) FROM supplier_payments) FROM purchases", [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            Ok(json!({ "rows": rows, "total": total, "open": counts.0, "unpaid": counts.1, "owed": counts.2 }))
        }
        "get_purchase" => purchase(connection, common::id(payload)?),
        "save_purchase" => save_purchase(connection, payload, user),
        "order_purchase" => {
            let id = common::id(payload)?;
            let (state, _, _, _) = status(connection, id)?;
            if state != "draft" { return Err(AppError::conflict("errors.documentImmutable")); }
            let number = number(connection, id)?;
            connection.execute("UPDATE purchases SET status='ordered',ordered_at=? WHERE id=?", params![common::now(), id])?;
            Ok(json!({ "id": id, "number": number }))
        }
        "receive_purchase" => receive(connection, payload, user),
        "cancel_purchase" => cancel(connection, common::id(payload)?, user),
        "delete_purchase" => {
            let id = common::id(payload)?;
            let (state, _, _, _) = status(connection, id)?;
            if state != "draft" { return Err(AppError::conflict("errors.documentImmutable")); }
            connection.execute("DELETE FROM purchases WHERE id=?", [id])?;
            Ok(json!({ "id": id }))
        }
        "pay_supplier" => pay(connection, payload, user),
        "restock_suggestions" => {
            let mut rows = common::rows(connection, &format!("SELECT p.id AS productId,p.sku,p.name,p.unit,p.cost,p.stock_qty AS stockQty,{THRESHOLD} AS threshold,{ON_ORDER} AS onOrder,p.supplier_id AS supplierId,s.name AS supplierName FROM products p LEFT JOIN suppliers s ON s.id=p.supplier_id WHERE p.active=1 AND p.stock_qty<={THRESHOLD} ORDER BY s.name IS NULL,s.name,p.name"), [])?;
            for row in &mut rows {
                let stock = row["stockQty"].as_i64().unwrap_or(0);
                let threshold = row["threshold"].as_i64().unwrap_or(0);
                let on_order = row["onOrder"].as_i64().unwrap_or(0);
                let target = if threshold > 0 { threshold.saturating_mul(2) } else { 1000 };
                let missing = (target as i128 - stock as i128 - on_order as i128).max(0);
                let rounded = (missing + 999) / 1000 * 1000;
                row["suggested"] = json!(money::integer(rounded)?);
            }
            Ok(json!(rows))
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}
