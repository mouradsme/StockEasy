use crate::{common, error::{AppError, Result}, models::{ProductInput, ProductPrice, ProductRow, Session}, money, permissions};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

pub fn product(connection: &Connection, id: i64) -> Result<ProductRow> {
    let mut product = connection.query_row("SELECT id,sku,name,unit,tax_rate,cost,stock_qty,min_stock,active,category_id,supplier_id FROM products WHERE id=?", [id], |row| Ok(ProductRow {
        id: row.get(0)?, sku: row.get(1)?, name: row.get(2)?, unit: row.get(3)?, tax_rate: row.get(4)?, cost: row.get(5)?, stock_qty: row.get(6)?, min_stock: row.get(7)?, active: row.get(8)?, category_id: row.get(9)?, supplier_id: row.get(10)?, prices: vec![], barcodes: vec![],
    }))?;
    let mut statement = connection.prepare("SELECT price_level_id,price FROM product_prices WHERE product_id=? ORDER BY price_level_id")?;
    product.prices = statement.query_map([id], |row| Ok(ProductPrice { price_level_id: row.get(0)?, price: row.get(1)? }))?.collect::<rusqlite::Result<_>>()?;
    let mut statement = connection.prepare("SELECT barcode FROM product_barcodes WHERE product_id=? ORDER BY barcode")?;
    product.barcodes = statement.query_map([id], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(product)
}

/// Next free automatic reference: P00001, P00002… Skips any number a user already typed by hand.
pub(crate) fn next_sku(connection: &Connection) -> Result<String> {
    let mut number: i64 = connection.query_row("SELECT COUNT(*)+1 FROM products", [], |row| row.get(0))?;
    loop {
        let sku = format!("P{number:05}");
        let taken: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE sku=?)", [&sku], |row| row.get(0))?;
        if !taken { return Ok(sku); }
        number += 1;
    }
}

fn save(connection: &Connection, mut input: ProductInput, session: &Session) -> Result<Value> {
    if input.sku.trim().is_empty() {
        input.sku = match input.id {
            Some(id) => connection.query_row("SELECT sku FROM products WHERE id=?", [id], |row| row.get(0)).map_err(|_| AppError::missing())?,
            None => next_sku(connection)?,
        };
    }
    common::text(&input.sku, 100)?;
    common::text(&input.name, 300)?;
    common::text(&input.unit, 32)?;
    money::rate(input.tax_rate)?;
    money::nonnegative(input.cost)?;
    money::nonnegative(input.min_stock)?;
    if input.prices.len() > 100 || input.barcodes.len() > 100 { return Err(AppError::invalid("errors.invalid")); }
    let mut prices = input.prices.clone();
    prices.sort_by_key(|price| price.price_level_id);
    let mut unique = HashSet::new();
    for price in &prices {
        money::nonnegative(price.price)?;
        if !unique.insert(price.price_level_id) { return Err(AppError::invalid("errors.duplicatePrice")); }
    }
    let mut barcodes = HashSet::new();
    for barcode in &input.barcodes { common::text(barcode, 200)?; if !barcodes.insert(barcode.trim()) { return Err(AppError::invalid("errors.duplicateBarcode")); } }
    let previous = input.id.map(|id| product(connection, id)).transpose()?;
    if previous.as_ref().map(|product| product.prices.as_slice()).unwrap_or(&[]) != prices.as_slice() { permissions::require(session, "prices.edit")?; }
    if input.initial_stock.is_some() {
        if input.id.is_some() { return Err(AppError::invalid("errors.initialStockOnly")); }
        permissions::require(session, "stock.adjust")?;
        money::nonnegative(input.initial_stock.unwrap_or(0))?;
    }
    let id = if let Some(id) = input.id {
        connection.execute("UPDATE products SET sku=?,name=?,unit=?,tax_rate=?,cost=?,min_stock=?,active=?,category_id=?,supplier_id=? WHERE id=?", params![input.sku.trim(), input.name.trim(), input.unit.trim(), input.tax_rate, input.cost, input.min_stock, input.active, input.category_id, input.supplier_id, id])?;
        id
    } else {
        connection.execute("INSERT INTO products(sku,name,unit,tax_rate,cost,min_stock,active,category_id,supplier_id) VALUES(?,?,?,?,?,?,?,?,?)", params![input.sku.trim(), input.name.trim(), input.unit.trim(), input.tax_rate, input.cost, input.min_stock, input.active, input.category_id, input.supplier_id])?;
        connection.last_insert_rowid()
    };
    connection.execute("DELETE FROM product_prices WHERE product_id=?", [id])?;
    for price in prices { connection.execute("INSERT INTO product_prices(product_id,price_level_id,price) VALUES(?,?,?)", params![id, price.price_level_id, price.price])?; }
    connection.execute("DELETE FROM product_barcodes WHERE product_id=?", [id])?;
    for barcode in &input.barcodes { connection.execute("INSERT INTO product_barcodes(barcode,product_id) VALUES(?,?)", params![barcode.trim(), id])?; }
    if let Some(qty) = input.initial_stock { super::stock::movement(connection, id, qty, "adjustment", None, "initial", session.user_id)?; }
    Ok(json!({ "id": id }))
}

pub fn handle(connection: &Connection, command: &str, payload: &Value, session: &Session) -> Result<Value> {
    match command {
        "get_product" => common::encode(product(connection, common::id(payload)?)?),
        "lookup_barcode" => {
            #[derive(Deserialize)] struct Input { code: String }
            let input: Input = common::decode(payload)?;
            common::text(&input.code, 200)?;
            let id = connection.query_row("SELECT p.id FROM product_barcodes b JOIN products p ON p.id=b.product_id WHERE b.barcode=? AND p.active=1", [input.code.trim()], |row| row.get::<_, i64>(0)).optional()?;
            common::encode(id.map(|id| product(connection, id)).transpose()?)
        }
        "search_products" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { #[serde(flatten)] page: common::Page, category_id: Option<i64>, #[serde(default)] include_inactive: bool }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            let query = format!("%{}%", input.page.query);
            let filter = "FROM products p WHERE (?2 IS NULL OR category_id=?2) AND (?3=1 OR active=1) AND (name LIKE ?1 OR sku LIKE ?1 OR EXISTS(SELECT 1 FROM product_barcodes b WHERE b.product_id=p.id AND b.barcode LIKE ?1))";
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![query, input.category_id, input.include_inactive], |row| row.get(0))?;
            let mut statement = connection.prepare(&format!("SELECT id {filter} ORDER BY name,id LIMIT ?4 OFFSET ?5"))?;
            let ids = statement.query_map(params![query, input.category_id, input.include_inactive, input.page.limit, input.page.offset], |row| row.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let rows = ids.into_iter().map(|id| product(connection, id)).collect::<Result<Vec<_>>>()?;
            Ok(json!({ "rows": rows, "total": total }))
        }
        "save_product" => save(connection, common::decode(payload)?, session),
        "delete_product" => {
            let id = common::id(payload)?;
            product(connection, id)?;
            let used: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM document_lines WHERE product_id=?1) OR EXISTS(SELECT 1 FROM stock_movements WHERE product_id=?1)", [id], |row| row.get(0))?;
            if used { connection.execute("UPDATE products SET active=0 WHERE id=?", [id])?; Ok(json!({ "archived": true })) }
            else { connection.execute("DELETE FROM products WHERE id=?", [id])?; Ok(json!({ "deleted": true })) }
        }
        "list_categories" => Ok(json!(common::rows(connection, "SELECT id,name FROM categories ORDER BY name", [])?)),
        "save_category" => {
            #[derive(Deserialize)] struct Input { id: Option<i64>, name: String }
            let input: Input = common::decode(payload)?;
            common::text(&input.name, 100)?;
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE categories SET name=? WHERE id=?", params![input.name.trim(), id])?)?; id
            } else { connection.execute("INSERT INTO categories(name) VALUES(?)", [input.name.trim()])?; connection.last_insert_rowid() };
            Ok(json!({ "id": id }))
        }
        "delete_category" => { common::changed(connection.execute("DELETE FROM categories WHERE id=?", [common::id(payload)?])?)?; Ok(Value::Null) }
        "list_price_levels" => {
            let mut levels = common::rows(connection, "SELECT id,name,position,is_default AS isDefault FROM price_levels ORDER BY position,id", [])?;
            for level in &mut levels { level["isDefault"] = json!(level["isDefault"] == 1); }
            Ok(json!(levels))
        }
        "save_price_level" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { id: Option<i64>, name: String, position: i64, is_default: bool }
            let input: Input = common::decode(payload)?;
            common::text(&input.name, 100)?;
            money::nonnegative(input.position)?;
            if input.is_default { connection.execute("UPDATE price_levels SET is_default=0", [])?; }
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE price_levels SET name=?,position=?,is_default=? WHERE id=?", params![input.name.trim(), input.position, input.is_default, id])?)?; id
            } else { connection.execute("INSERT INTO price_levels(name,position,is_default) VALUES(?,?,?)", params![input.name.trim(), input.position, input.is_default])?; connection.last_insert_rowid() };
            let count: i64 = connection.query_row("SELECT COUNT(*) FROM price_levels WHERE is_default=1", [], |row| row.get(0))?;
            if count != 1 { return Err(AppError::conflict("errors.defaultPriceLevel")); }
            Ok(json!({ "id": id }))
        }
        "delete_price_level" => {
            let id = common::id(payload)?;
            let default: bool = connection.query_row("SELECT is_default FROM price_levels WHERE id=?", [id], |row| row.get(0))?;
            if default { return Err(AppError::conflict("errors.defaultPriceLevel")); }
            connection.execute("DELETE FROM product_prices WHERE price_level_id=?", [id])?;
            connection.execute("DELETE FROM price_levels WHERE id=?", [id])?;
            Ok(Value::Null)
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}