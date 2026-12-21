use crate::{common, error::{AppError, Result}, models::Session, money};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn movement(connection: &Connection, product_id: i64, qty: i64, kind: &str, document_id: Option<i64>, reason: &str, user_id: i64) -> Result<()> {
    money::integer(qty as i128)?;
    if qty == 0 { return Ok(()); }
    let current: i64 = connection.query_row("SELECT stock_qty FROM products WHERE id=?", [product_id], |row| row.get(0))?;
    let next = money::add(current, qty)?;
    if next < 0 && !super::settings::flag(connection, "stock.allowNegative")? { return Err(AppError::conflict("errors.insufficientStock")); }
    connection.execute("INSERT INTO stock_movements(product_id,document_id,kind,qty,reason,user_id,created_at) VALUES(?,?,?,?,?,?,?)", params![product_id, document_id, kind, qty, reason, user_id, common::now()])?;
    connection.execute("UPDATE products SET stock_qty=? WHERE id=?", params![next, product_id])?;
    Ok(())
}

pub fn handle(connection: &Connection, command: &str, payload: &Value, session: &Session) -> Result<Value> {
    match command {
        "stock_adjust" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { product_id: i64, counted_qty: i64, reason: String }
            let input: Input = common::decode(payload)?;
            money::nonnegative(input.counted_qty)?;
            common::text(&input.reason, 2000)?;
            let current: i64 = connection.query_row("SELECT stock_qty FROM products WHERE id=?", [input.product_id], |row| row.get(0))?;
            let delta = money::integer(input.counted_qty as i128 - current as i128)?;
            movement(connection, input.product_id, delta, "adjustment", None, &input.reason, session.user_id)?;
            Ok(json!({ "delta": delta }))
        }
        "stock_batch" => {
            // Several products at once: "set" records counted quantities, "add" adds (or removes, when negative) a quantity.
            // The whole batch runs in the command's transaction, so it is applied entirely or not at all.
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Line { product_id: i64, qty: i64 }
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { mode: String, reason: String, lines: Vec<Line> }
            let input: Input = common::decode(payload)?;
            let setting = match input.mode.as_str() { "set" => true, "add" => false, _ => return Err(AppError::invalid("errors.invalid")) };
            common::text(&input.reason, 2000)?;
            if input.lines.is_empty() || input.lines.len() > 5000 { return Err(AppError::invalid("errors.invalid")); }
            let mut seen = std::collections::HashSet::new();
            for line in &input.lines {
                if !seen.insert(line.product_id) { return Err(AppError::invalid("errors.invalid")); }
                money::integer(line.qty as i128)?;
                if setting { money::nonnegative(line.qty)?; }
            }
            let reason = input.reason.trim();
            let (mut changed, mut unchanged) = (0, 0);
            for line in &input.lines {
                let current: i64 = connection.query_row("SELECT stock_qty FROM products WHERE id=?", [line.product_id], |row| row.get(0))?;
                let delta = if setting { money::integer(line.qty as i128 - current as i128)? } else { line.qty };
                if delta == 0 { unchanged += 1; continue; }
                movement(connection, line.product_id, delta, "adjustment", None, reason, session.user_id)?;
                changed += 1;
            }
            Ok(json!({ "changed": changed, "unchanged": unchanged }))
        }
        "stock_list" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { #[serde(flatten)] page: common::Page, #[serde(default)] low_only: bool, #[serde(default)] category_id: Option<i64>, #[serde(default)] status: Option<String> }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            // "attention" = everything at or under its minimum (what the dashboard and notifications link to).
            let status = input.status.clone().unwrap_or_else(|| if input.low_only { "attention".into() } else { "all".into() });
            if !["all", "ok", "low", "out", "attention"].contains(&status.as_str()) { return Err(AppError::invalid("errors.invalid")); }
            let query = format!("%{}%", input.page.query);
            let base = "FROM (SELECT p.id,p.sku,p.name,p.unit,p.cost,p.stock_qty,p.min_stock,p.active,p.category_id,c.name AS category_name,CASE WHEN p.min_stock>0 THEN p.min_stock ELSE (SELECT CAST(value AS INTEGER) FROM settings WHERE key='stock.lowThreshold') END AS threshold FROM products p LEFT JOIN categories c ON c.id=p.category_id) s WHERE (s.name LIKE ?1 OR s.sku LIKE ?1) AND (?2 IS NULL OR s.category_id=?2)";
            let filter = format!("{base} AND (?3='all' OR (s.active=1 AND CASE ?3 WHEN 'out' THEN s.stock_qty<=0 WHEN 'low' THEN s.stock_qty>0 AND s.stock_qty<=s.threshold WHEN 'attention' THEN s.stock_qty<=s.threshold ELSE s.stock_qty>s.threshold END))");
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![query, input.category_id, status], |row| row.get(0))?;
            let rows = common::rows(connection, &format!("SELECT s.id,s.sku,s.name,s.unit,s.cost,s.stock_qty AS stockQty,s.min_stock AS minStock,s.threshold,s.active,s.category_name AS categoryName {filter} ORDER BY s.name,s.id LIMIT ?4 OFFSET ?5"), params![query, input.category_id, status, input.page.limit, input.page.offset])?;
            let (ok, low, out): (i64, i64, i64) = connection.query_row(&format!("SELECT COALESCE(SUM(s.active=1 AND s.stock_qty>s.threshold),0),COALESCE(SUM(s.active=1 AND s.stock_qty>0 AND s.stock_qty<=s.threshold),0),COALESCE(SUM(s.active=1 AND s.stock_qty<=0),0) {base}"), params![query, input.category_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            let mut statement = connection.prepare(&format!("SELECT s.cost,s.stock_qty {filter}"))?;
            let items = statement.query_map(params![query, input.category_id, status], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            let mut value = 0;
            for item in items { let (cost, qty) = item?; value = money::add(value, money::integer(money::round_div(cost as i128 * qty as i128, 1000)?)?)?; }
            Ok(json!({ "rows": rows, "total": total, "value": value, "counts": { "ok": ok, "low": low, "out": out } }))
        }
        "stock_movements" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { product_id: Option<i64>, from: Option<String>, to: Option<String>, #[serde(default)] category_id: Option<i64>, #[serde(default)] direction: Option<String>, #[serde(flatten)] page: common::Page }
            let input: Input = common::decode(payload)?;
            common::period(&input.from, &input.to)?;
            common::page(input.page.limit, input.page.offset)?;
            if let Some(direction) = &input.direction { if direction != "in" && direction != "out" { return Err(AppError::invalid("errors.invalid")); } }
            let query = format!("%{}%", input.page.query);
            let base = "FROM stock_movements m JOIN products p ON p.id=m.product_id LEFT JOIN users u ON u.id=m.user_id LEFT JOIN documents d ON d.id=m.document_id LEFT JOIN purchases pu ON pu.id=m.purchase_id WHERE (?1 IS NULL OR m.product_id=?1) AND (?2 IS NULL OR substr(m.created_at,1,10)>=?2) AND (?3 IS NULL OR substr(m.created_at,1,10)<=?3) AND (?4 IS NULL OR p.category_id=?4) AND (p.name LIKE ?5 OR p.sku LIKE ?5)";
            let filter = format!("{base} AND (?6 IS NULL OR (?6='in' AND m.qty>0) OR (?6='out' AND m.qty<0))");
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![input.product_id, input.from, input.to, input.category_id, query, input.direction], |row| row.get(0))?;
            let rows = common::rows(connection, &format!("SELECT m.id,m.product_id AS productId,p.sku,p.name,p.unit,m.document_id AS documentId,COALESCE(d.number,pu.number) AS reference,m.kind,m.qty,m.reason,m.user_id AS userId,u.display_name AS userName,m.created_at AS createdAt {filter} ORDER BY m.id DESC LIMIT ?7 OFFSET ?8"), params![input.product_id, input.from, input.to, input.category_id, query, input.direction, input.page.limit, input.page.offset])?;
            let (entries, exits): (i64, i64) = connection.query_row(&format!("SELECT COALESCE(SUM(m.qty>0),0),COALESCE(SUM(m.qty<0),0) {base}"), params![input.product_id, input.from, input.to, input.category_id, query], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(json!({ "rows": rows, "total": total, "counts": { "in": entries, "out": exits } }))
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}