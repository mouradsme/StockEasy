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
        "stock_list" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { #[serde(flatten)] page: common::Page, #[serde(default)] low_only: bool }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            let query = format!("%{}%", input.page.query);
            let filter = "FROM products WHERE (name LIKE ?1 OR sku LIKE ?1) AND (?2=0 OR (active=1 AND stock_qty<=CASE WHEN min_stock>0 THEN min_stock ELSE (SELECT CAST(value AS INTEGER) FROM settings WHERE key='stock.lowThreshold') END))";
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![query, input.low_only], |row| row.get(0))?;
            let rows = common::rows(connection, &format!("SELECT id,sku,name,unit,cost,stock_qty AS stockQty,min_stock AS minStock,CASE WHEN min_stock>0 THEN min_stock ELSE (SELECT CAST(value AS INTEGER) FROM settings WHERE key='stock.lowThreshold') END AS threshold {filter} ORDER BY name,id LIMIT ?3 OFFSET ?4"), params![query, input.low_only, input.page.limit, input.page.offset])?;
            let mut statement = connection.prepare(&format!("SELECT cost,stock_qty {filter}"))?;
            let items = statement.query_map(params![query, input.low_only], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            let mut value = 0;
            for item in items { let (cost, qty) = item?; value = money::add(value, money::integer(money::round_div(cost as i128 * qty as i128, 1000)?)?)?; }
            Ok(json!({ "rows": rows, "total": total, "value": value }))
        }
        "stock_movements" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { product_id: Option<i64>, from: Option<String>, to: Option<String>, #[serde(flatten)] page: common::Page }
            let input: Input = common::decode(payload)?;
            common::period(&input.from, &input.to)?;
            common::page(input.page.limit, input.page.offset)?;
            let filter = "FROM stock_movements m JOIN products p ON p.id=m.product_id WHERE (?1 IS NULL OR m.product_id=?1) AND (?2 IS NULL OR substr(m.created_at,1,10)>=?2) AND (?3 IS NULL OR substr(m.created_at,1,10)<=?3)";
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![input.product_id, input.from, input.to], |row| row.get(0))?;
            let rows = common::rows(connection, &format!("SELECT m.id,m.product_id AS productId,p.sku,p.name,m.document_id AS documentId,m.kind,m.qty,m.reason,m.user_id AS userId,m.created_at AS createdAt {filter} ORDER BY m.id DESC LIMIT ?4 OFFSET ?5"), params![input.product_id, input.from, input.to, input.page.limit, input.page.offset])?;
            Ok(json!({ "rows": rows, "total": total }))
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}