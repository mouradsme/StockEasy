use crate::{common, error::{AppError, Result}, models::{ProductAttribute, ProductInput, ProductPrice, ProductRow, Session}, money, permissions};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

/// What a product is sold in: piece, linear metre, square metre or cubic metre.
const UNITS: [&str; 4] = ["U", "ML", "M2", "M3"];
/// What an attribute can measure for the quantity of a product sold in ML, M2 or M3.
const DIMENSIONS: [&str; 3] = ["length", "width", "thickness"];

/// Maps a catalogue file's unit (or a quantity formula) to one of the four units.
fn unit_code(unit: &str, formula: &str) -> &'static str {
    let formula = formula.to_lowercase();
    if formula.contains("largeur") { return if formula.contains("paisseur") { "M3" } else { "M2" }; }
    if formula.contains("longueur") { return "ML"; }
    match unit.trim().to_lowercase().as_str() {
        "m3" | "m³" => "M3",
        "m2" | "m²" => "M2",
        "ml" | "m" | "mètre" | "metre" | "meter" => "ML",
        other if other.starts_with('m') && other.contains("lin") => "ML",
        _ => "U",
    }
}

fn check_unit(unit: &str) -> Result<()> {
    if !UNITS.contains(&unit.trim()) { return Err(AppError::invalid("errors.invalidUnit")); }
    Ok(())
}

pub fn product(connection: &Connection, id: i64) -> Result<ProductRow> {
    let mut product = connection.query_row("SELECT id,sku,name,unit,tax_rate,cost,stock_qty,min_stock,active,category_id,supplier_id,brand_id,parent_id,(SELECT COUNT(*) FROM products v WHERE v.parent_id=products.id AND v.active=1) FROM products WHERE id=?", [id], |row| Ok(ProductRow {
        id: row.get(0)?, sku: row.get(1)?, name: row.get(2)?, unit: row.get(3)?, tax_rate: row.get(4)?, cost: row.get(5)?, stock_qty: row.get(6)?, min_stock: row.get(7)?, active: row.get(8)?, category_id: row.get(9)?, supplier_id: row.get(10)?,
        brand_id: row.get(11)?, parent_id: row.get(12)?, variant_count: row.get(13)?, prices: vec![], barcodes: vec![], attributes: vec![],
    }))?;
    // A variant also asks the counter attributes of the item it belongs to.
    let mut statement = connection.prepare("SELECT a.id,COALESCE((SELECT value FROM product_attributes WHERE product_id=?1 AND attribute_id=a.id),'') FROM attributes a
        WHERE a.id IN (SELECT attribute_id FROM product_attributes WHERE product_id=?1) OR (a.at_sale=1 AND a.id IN (SELECT attribute_id FROM product_attributes WHERE product_id=?2)) ORDER BY a.position,a.name")?;
    product.attributes = statement.query_map(params![id, product.parent_id], |row| Ok(ProductAttribute { attribute_id: row.get(0)?, value: row.get(1)? }))?.collect::<rusqlite::Result<_>>()?;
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
    check_unit(&input.unit)?;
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
    if let Some(parent) = input.parent_id {
        if Some(parent) == input.id { return Err(AppError::invalid("errors.invalidParent")); }
        let grandparent: Option<i64> = connection.query_row("SELECT parent_id FROM products WHERE id=?", [parent], |row| row.get(0))?;
        if grandparent.is_some() { return Err(AppError::invalid("errors.invalidParent")); }
        if let Some(id) = input.id {
            let children: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE parent_id=?)", [id], |row| row.get(0))?;
            if children { return Err(AppError::invalid("errors.invalidParent")); }
        }
    }
    if let Some(attributes) = &input.attributes {
        if attributes.len() > 50 { return Err(AppError::invalid("errors.invalid")); }
        let mut seen = HashSet::new();
        for attribute in attributes {
            if !seen.insert(attribute.attribute_id) { return Err(AppError::invalid("errors.invalid")); }
            if attribute.value.len() > 100 || attribute.value.contains('\0') { return Err(AppError::invalid("errors.invalid")); }
        }
    }
    let previous = input.id.map(|id| product(connection, id)).transpose()?;
    if previous.as_ref().map(|product| product.prices.as_slice()).unwrap_or(&[]) != prices.as_slice() { permissions::require(session, "prices.edit")?; }
    if input.initial_stock.is_some() {
        if input.id.is_some() { return Err(AppError::invalid("errors.initialStockOnly")); }
        permissions::require(session, "stock.adjust")?;
        money::nonnegative(input.initial_stock.unwrap_or(0))?;
    }
    let id = if let Some(id) = input.id {
        connection.execute("UPDATE products SET sku=?,name=?,unit=?,tax_rate=?,cost=?,min_stock=?,active=?,category_id=?,supplier_id=?,brand_id=?,parent_id=? WHERE id=?", params![input.sku.trim(), input.name.trim(), input.unit.trim(), input.tax_rate, input.cost, input.min_stock, input.active, input.category_id, input.supplier_id, input.brand_id, input.parent_id, id])?;
        id
    } else {
        connection.execute("INSERT INTO products(sku,name,unit,tax_rate,cost,min_stock,active,category_id,supplier_id,brand_id,parent_id) VALUES(?,?,?,?,?,?,?,?,?,?,?)", params![input.sku.trim(), input.name.trim(), input.unit.trim(), input.tax_rate, input.cost, input.min_stock, input.active, input.category_id, input.supplier_id, input.brand_id, input.parent_id])?;
        connection.last_insert_rowid()
    };
    connection.execute("DELETE FROM product_prices WHERE product_id=?", [id])?;
    for price in prices { connection.execute("INSERT INTO product_prices(product_id,price_level_id,price) VALUES(?,?,?)", params![id, price.price_level_id, price.price])?; }
    connection.execute("DELETE FROM product_barcodes WHERE product_id=?", [id])?;
    for barcode in &input.barcodes { connection.execute("INSERT INTO product_barcodes(barcode,product_id) VALUES(?,?)", params![barcode.trim(), id])?; }
    if let Some(attributes) = &input.attributes { set_attributes(connection, id, attributes)?; }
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
            struct Input {
                #[serde(flatten)] page: common::Page, category_id: Option<i64>, #[serde(default)] include_inactive: bool,
                /// Leave out items whose variants are sold instead (the till and document pickers).
                #[serde(default)] sellable: bool,
                /// The till lists an item once; its variants are picked from it.
                #[serde(default)] grouped: bool,
                #[serde(default)] brand_id: Option<i64>, #[serde(default)] parent_id: Option<i64>,
            }
            let input: Input = common::decode(payload)?;
            common::page(input.page.limit, input.page.offset)?;
            // Every word must be found, in any order and anywhere: "bois 6 400" finds "Bois Rouge 400cm 6eme".
            let words: Vec<String> = input.page.query.split_whitespace().take(10).map(folded).collect();
            let mut filter = String::from("FROM products p WHERE (?2 IS NULL OR category_id=?2) AND (?3=1 OR active=1)
                AND (?6=0 OR NOT EXISTS(SELECT 1 FROM products v WHERE v.parent_id=p.id AND v.active=1))
                AND (?7 IS NULL OR p.brand_id=?7) AND (?8 IS NULL OR p.parent_id=?8)
                AND (?9=0 OR p.parent_id IS NULL OR NOT EXISTS(SELECT 1 FROM products m WHERE m.id=p.parent_id AND m.active=1))");
            // Names where the words start a word come first, so "6" lists "6eme" before "76mm".
            let mut order = String::from("0+0");
            for index in 0..words.len() {
                let (word, name) = (index + 10, fold_sql("p.name"));
                filter.push_str(&format!(" AND ({name} LIKE '%'||?{word}||'%' OR p.sku LIKE '%'||?{word}||'%'
                    OR EXISTS(SELECT 1 FROM product_barcodes b WHERE b.product_id=p.id AND b.barcode LIKE '%'||?{word}||'%')
                    OR EXISTS(SELECT 1 FROM brands r WHERE r.id=p.brand_id AND {} LIKE '%'||?{word}||'%'))", fold_sql("r.name")));
                order.push_str(&format!("+((' '||{name}) LIKE '% '||?{word}||'%')"));
            }
            let flag = |value: bool| rusqlite::types::Value::from(value);
            let number = |value: Option<i64>| value.map_or(rusqlite::types::Value::Null, rusqlite::types::Value::from);
            let mut values = vec![rusqlite::types::Value::Null, number(input.category_id), flag(input.include_inactive),
                rusqlite::types::Value::from(i64::from(input.page.limit)), rusqlite::types::Value::from(i64::from(input.page.offset)),
                flag(input.sellable), number(input.brand_id), number(input.parent_id), flag(input.grouped)];
            values.extend(words.into_iter().map(rusqlite::types::Value::from));
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), rusqlite::params_from_iter(&values), |row| row.get(0))?;
            let mut statement = connection.prepare(&format!("SELECT id {filter} ORDER BY {order} DESC,name,id LIMIT ?4 OFFSET ?5"))?;
            let ids = statement.query_map(rusqlite::params_from_iter(&values), |row| row.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let rows = ids.into_iter().map(|id| product(connection, id)).collect::<Result<Vec<_>>>()?;
            Ok(json!({ "rows": rows, "total": total }))
        }
        "save_product" => save(connection, common::decode(payload)?, session),
        "delete_product" => {
            let id = common::id(payload)?;
            product(connection, id)?;
            let parent: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE parent_id=?)", [id], |row| row.get(0))?;
            if parent { return Err(AppError::conflict("errors.productHasVariants")); }
            let used: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM document_lines WHERE product_id=?1) OR EXISTS(SELECT 1 FROM stock_movements WHERE product_id=?1)", [id], |row| row.get(0))?;
            if used { connection.execute("UPDATE products SET active=0 WHERE id=?", [id])?; Ok(json!({ "archived": true })) }
            else { connection.execute("DELETE FROM products WHERE id=?", [id])?; Ok(json!({ "deleted": true })) }
        }
        "list_categories" => Ok(json!(common::rows(connection, "SELECT id,name,unit,qty_formula AS qtyFormula FROM categories ORDER BY name", [])?)),
        "save_category" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { id: Option<i64>, name: String, #[serde(default)] unit: String, #[serde(default)] qty_formula: String }
            let input: Input = common::decode(payload)?;
            common::text(&input.name, 100)?;
            formula(&input.qty_formula)?;
            if !input.unit.trim().is_empty() { check_unit(&input.unit)?; }
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE categories SET name=?,unit=?,qty_formula=? WHERE id=?", params![input.name.trim(), input.unit.trim(), input.qty_formula.trim(), id])?)?; id
            } else { connection.execute("INSERT INTO categories(name,unit,qty_formula) VALUES(?,?,?)", params![input.name.trim(), input.unit.trim(), input.qty_formula.trim()])?; connection.last_insert_rowid() };
            Ok(json!({ "id": id }))
        }
        "list_brands" => Ok(json!(common::rows(connection, "SELECT b.id,b.name,(SELECT COUNT(*) FROM products p WHERE p.brand_id=b.id) AS products FROM brands b ORDER BY b.name", [])?)),
        "save_brand" => {
            #[derive(Deserialize)] struct Input { id: Option<i64>, name: String }
            let input: Input = common::decode(payload)?;
            common::text(&input.name, 100)?;
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE brands SET name=? WHERE id=?", params![input.name.trim(), id])?)?; id
            } else { connection.execute("INSERT INTO brands(name) VALUES(?)", [input.name.trim()])?; connection.last_insert_rowid() };
            Ok(json!({ "id": id }))
        }
        "delete_brand" => { common::changed(connection.execute("DELETE FROM brands WHERE id=?", [common::id(payload)?])?)?; Ok(Value::Null) }
        "list_attributes" => {
            let mut rows = common::rows(connection, "SELECT id,name,unit,position,at_sale AS atSale,dimension FROM attributes ORDER BY position,name", [])?;
            for row in &mut rows {
                let id = row["id"].as_i64().ok_or_else(AppError::internal)?;
                let mut statement = connection.prepare("SELECT value FROM attribute_values WHERE attribute_id=? ORDER BY position,id")?;
                row["atSale"] = json!(row["atSale"] == 1);
                row["values"] = json!(statement.query_map([id], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?);
            }
            Ok(json!(rows))
        }
        "save_attribute" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { id: Option<i64>, name: String, #[serde(default)] unit: String, #[serde(default)] position: i64, #[serde(default)] values: Vec<String>, #[serde(default)] at_sale: bool, #[serde(default)] dimension: String }
            let input: Input = common::decode(payload)?;
            let previous: Option<String> = match input.id {
                Some(id) => Some(connection.query_row("SELECT unit FROM attributes WHERE id=?", [id], |row| row.get(0))?),
                None => None,
            };
            let id = save_attribute(connection, input.id, &input.name, &input.unit, input.position, &input.values, true)?;
            if let Some(previous) = previous.filter(|_| !input.dimension.is_empty()) { convert_sizes(connection, id, &previous, input.unit.trim())?; }
            connection.execute("UPDATE attributes SET at_sale=? WHERE id=?", params![input.at_sale, id])?;
            set_dimension(connection, id, &input.dimension)?;
            Ok(json!({ "id": id }))
        }
        "delete_attribute" => { common::changed(connection.execute("DELETE FROM attributes WHERE id=?", [common::id(payload)?])?)?; Ok(Value::Null) }
        "generate_variants" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { product_id: i64, axes: Vec<Axis>, #[serde(default)] brand_ids: Vec<i64> }
            let input: Input = common::decode(payload)?;
            Ok(json!({ "created": generate(connection, input.product_id, &input.axes, &input.brand_ids)? }))
        }
        "apply_parent_prices" => {
            let id = common::id(payload)?;
            let parent = product(connection, id)?;
            let mut statement = connection.prepare("SELECT id FROM products WHERE parent_id=?")?;
            let children = statement.query_map([id], |row| row.get::<_, i64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for child in &children {
                connection.execute("DELETE FROM product_prices WHERE product_id=?", [child])?;
                for price in &parent.prices { connection.execute("INSERT INTO product_prices(product_id,price_level_id,price) VALUES(?,?,?)", params![child, price.price_level_id, price.price])?; }
                connection.execute("UPDATE products SET cost=?,tax_rate=? WHERE id=?", params![parent.cost, parent.tax_rate, child])?;
            }
            Ok(json!({ "updated": children.len() }))
        }
        "import_catalog" => import(connection, common::decode(payload)?),
        "delete_category" => { common::changed(connection.execute("DELETE FROM categories WHERE id=?", [common::id(payload)?])?)?; Ok(Value::Null) }
        "list_price_levels" => {
            let mut levels = common::rows(connection, "SELECT id,name,position,is_default AS isDefault FROM price_levels ORDER BY position,id", [])?;
            for level in &mut levels { level["isDefault"] = json!(level["isDefault"] == 1); }
            Ok(json!(levels))
        }
        // The price typed at the counter for an article that had none, kept for next time.
        "set_price" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Input { product_id: i64, price_level_id: i64, price: i64 }
            let input: Input = common::decode(payload)?;
            money::positive(input.price)?;
            product(connection, input.product_id)?;
            connection.execute("INSERT INTO product_prices(product_id,price_level_id,price) VALUES(?,?,?) ON CONFLICT(product_id,price_level_id) DO UPDATE SET price=excluded.price", params![input.product_id, input.price_level_id, input.price])?;
            Ok(json!({ "id": input.product_id }))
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

/// Checks a quantity formula's characters and length. The frontend parses and evaluates it.
fn formula(text: &str) -> Result<()> {
    if text.len() > 500 || !text.chars().all(|c| c.is_alphanumeric() || " +-*/().,_".contains(c)) { return Err(AppError::invalid("errors.invalidFormula")); }
    Ok(())
}

/// Only one attribute gives each dimension: the latest one chosen.
fn set_dimension(connection: &Connection, id: i64, dimension: &str) -> Result<()> {
    if !dimension.is_empty() {
        if !DIMENSIONS.contains(&dimension) { return Err(AppError::invalid("errors.invalid")); }
    }
    connection.execute("UPDATE attributes SET dimension=? WHERE id=?", params![dimension, id])?;
    Ok(())
}

/// Rewrites the sizes products hold when their attribute changes unit, so each size stays the same.
fn convert_sizes(connection: &Connection, attribute_id: i64, from: &str, to: &str) -> Result<()> {
    let millimetres = |unit: &str| match unit.trim().to_lowercase().as_str() { "mm" => Some(1.0), "cm" => Some(10.0), "dm" => Some(100.0), "m" | "" => Some(1000.0), _ => None };
    let (Some(from), Some(to)) = (millimetres(from), millimetres(to)) else { return Ok(()) };
    if from == to { return Ok(()); }
    let mut statement = connection.prepare("SELECT product_id,value FROM product_attributes WHERE attribute_id=?")?;
    let rows = statement.query_map([attribute_id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for (product_id, value) in rows {
        let Ok(number) = value.trim().replace(',', ".").parse::<f64>() else { continue };
        let text = format!("{:.9}", number * from / to);
        connection.execute("UPDATE product_attributes SET value=? WHERE product_id=? AND attribute_id=?", params![text.trim_end_matches('0').trim_end_matches('.'), product_id, attribute_id])?;
    }
    Ok(())
}

/// Accented letters typed or left out match each other. SQLite's LIKE already ignores the case of plain letters.
const ACCENTS: [(char, char); 12] = [('é', 'e'), ('è', 'e'), ('ê', 'e'), ('É', 'e'), ('È', 'e'), ('à', 'a'), ('â', 'a'), ('î', 'i'), ('ï', 'i'), ('ô', 'o'), ('û', 'u'), ('ç', 'c')];

pub(super) fn folded(word: &str) -> String {
    word.chars().map(|letter| ACCENTS.iter().find(|(from, _)| *from == letter).map_or(letter, |(_, to)| *to)).collect()
}

fn fold_sql(column: &str) -> String {
    ACCENTS.iter().fold(column.to_string(), |sql, (from, to)| format!("replace({sql},'{from}','{to}')"))
}

fn set_attributes(connection: &Connection, id: i64, attributes: &[ProductAttribute]) -> Result<()> {
    connection.execute("DELETE FROM product_attributes WHERE product_id=?", [id])?;
    for attribute in attributes {
        // A blank value is kept for a counter attribute: that is how a product asks for it at sale time.
        if attribute.value.trim().is_empty() && !at_sale(connection, attribute.attribute_id)? { continue; }
        connection.execute("INSERT INTO product_attributes(product_id,attribute_id,value) VALUES(?,?,?)", params![id, attribute.attribute_id, attribute.value.trim()])?;
    }
    Ok(())
}

fn at_sale(connection: &Connection, id: i64) -> Result<bool> {
    Ok(connection.query_row("SELECT at_sale FROM attributes WHERE id=?", [id], |row| row.get(0))?)
}

/// Creates or renames an attribute and adds any values it does not have yet (or replaces them when `replace`).
fn save_attribute(connection: &Connection, id: Option<i64>, name: &str, unit: &str, position: i64, values: &[String], replace: bool) -> Result<i64> {
    common::text(name, 100)?;
    if unit.len() > 16 || unit.contains('\0') || values.len() > 500 { return Err(AppError::invalid("errors.invalid")); }
    money::nonnegative(position)?;
    let id = if let Some(id) = id {
        common::changed(connection.execute("UPDATE attributes SET name=?,unit=?,position=? WHERE id=?", params![name.trim(), unit.trim(), position, id])?)?; id
    } else { connection.execute("INSERT INTO attributes(name,unit,position) VALUES(?,?,?)", params![name.trim(), unit.trim(), position])?; connection.last_insert_rowid() };
    if replace { connection.execute("DELETE FROM attribute_values WHERE attribute_id=?", [id])?; }
    let start: i64 = connection.query_row("SELECT COALESCE(MAX(position)+1,0) FROM attribute_values WHERE attribute_id=?", [id], |row| row.get(0))?;
    for (index, value) in values.iter().enumerate() {
        common::text(value, 100)?;
        connection.execute("INSERT OR IGNORE INTO attribute_values(attribute_id,value,position) VALUES(?,?,?)", params![id, value.trim(), start + index as i64])?;
    }
    Ok(id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Axis { attribute_id: i64, values: Vec<String> }

/// Creates the variants of an item for every combination of the given attribute values (and brands) it does not have yet.
/// New variants copy the item's unit, category, VAT, cost, supplier and prices. Returns how many were created.
fn generate(connection: &Connection, parent_id: i64, axes: &[Axis], brand_ids: &[i64]) -> Result<i64> {
    let parent = product(connection, parent_id)?;
    if parent.parent_id.is_some() { return Err(AppError::invalid("errors.invalidParent")); }
    let mut seen = HashSet::new();
    let mut resolved: Vec<(i64, String, Vec<String>)> = Vec::new();
    for axis in axes {
        if !seen.insert(axis.attribute_id) { return Err(AppError::invalid("errors.invalid")); }
        if at_sale(connection, axis.attribute_id)? { continue; }
        let unit: String = connection.query_row("SELECT unit FROM attributes WHERE id=?", [axis.attribute_id], |row| row.get(0))?;
        let mut values: Vec<String> = Vec::new();
        for value in &axis.values { common::text(value, 100)?; if !values.iter().any(|known| known.eq_ignore_ascii_case(value.trim())) { values.push(value.trim().to_string()); } }
        if values.is_empty() { continue; }
        resolved.push((axis.attribute_id, unit, values));
    }
    let mut brands: Vec<Option<(i64, String)>> = Vec::new();
    for id in brand_ids {
        let name: String = connection.query_row("SELECT name FROM brands WHERE id=?", [id], |row| row.get(0))?;
        if !brands.iter().flatten().any(|(known, _)| known == id) { brands.push(Some((*id, name))); }
    }
    if brands.is_empty() { brands.push(None); }
    if resolved.is_empty() && brands == [None] { return Err(AppError::invalid("errors.noVariantAxes")); }
    let mut combinations: Vec<Vec<(i64, String, String)>> = vec![vec![]];
    for (attribute, unit, values) in &resolved {
        let mut next = Vec::new();
        for combination in &combinations { for value in values { let mut item = combination.clone(); item.push((*attribute, value.clone(), unit.clone())); next.push(item); } }
        combinations = next;
        if combinations.len() * brands.len() > 2000 { return Err(AppError::invalid("errors.tooManyVariants")); }
    }
    // Existing variants, as (brand, sorted attribute values) keys.
    let mut statement = connection.prepare("SELECT id,brand_id FROM products WHERE parent_id=?")?;
    let existing_rows = statement.query_map([parent_id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut existing = HashSet::new();
    for (id, brand) in existing_rows {
        let mut values = Vec::new();
        for item in product(connection, id)?.attributes { if !at_sale(connection, item.attribute_id)? { values.push((item.attribute_id, item.value.to_lowercase())); } }
        values.sort();
        existing.insert((brand, values));
    }
    let mut created = 0;
    for brand in &brands {
        for combination in &combinations {
            let mut key = combination.iter().map(|(attribute, value, _)| (*attribute, value.to_lowercase())).collect::<Vec<_>>();
            key.sort();
            if !existing.insert((brand.as_ref().map(|(id, _)| *id), key)) { continue; }
            let mut name = parent.name.clone();
            for (_, value, unit) in combination { name.push(' '); name.push_str(value); name.push_str(unit); }
            if let Some((_, brand_name)) = brand { name.push(' '); name.push_str(brand_name); }
            let sku = next_sku(connection)?;
            connection.execute("INSERT INTO products(sku,name,unit,tax_rate,cost,min_stock,active,category_id,supplier_id,brand_id,parent_id) VALUES(?,?,?,?,?,?,1,?,?,?,?)",
                params![sku, name, parent.unit, parent.tax_rate, parent.cost, parent.min_stock, parent.category_id, parent.supplier_id, brand.as_ref().map(|(id, _)| *id).or(parent.brand_id), parent_id])?;
            let id = connection.last_insert_rowid();
            for price in &parent.prices { connection.execute("INSERT INTO product_prices(product_id,price_level_id,price) VALUES(?,?,?)", params![id, price.price_level_id, price.price])?; }
            let mut attributes = parent.attributes.iter().filter(|item| !combination.iter().any(|(attribute, _, _)| *attribute == item.attribute_id)).cloned().collect::<Vec<_>>();
            attributes.extend(combination.iter().map(|(attribute, value, _)| ProductAttribute { attribute_id: *attribute, value: value.clone() }));
            set_attributes(connection, id, &attributes)?;
            created += 1;
        }
    }
    Ok(created)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogAttribute { name: String, #[serde(default)] unit: String, #[serde(default)] values: Vec<String>, #[serde(default)] dimension: String }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogAxis { attribute: String, values: Vec<String> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogItem {
    name: String, #[serde(default)] unit: Option<String>,
    #[serde(default)] attributes: Vec<CatalogAxis>, #[serde(default)] brands: Vec<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogCategory { name: String, #[serde(default)] unit: String, #[serde(default)] qty_formula: String, #[serde(default)] items: Vec<CatalogItem> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalog { #[serde(default)] brands: Vec<String>, #[serde(default)] attributes: Vec<CatalogAttribute>, #[serde(default)] categories: Vec<CatalogCategory> }

fn find(connection: &Connection, sql: &str, name: &str) -> Result<Option<i64>> {
    Ok(connection.query_row(sql, [name.trim()], |row| row.get(0)).optional()?)
}

/// Adds a ready-made catalogue: brands, attributes, categories and their items with generated variants.
/// Running it again only adds what is missing; prices are left for the shop to fill in.
fn import(connection: &Connection, catalog: Catalog) -> Result<Value> {
    if catalog.brands.len() > 500 || catalog.attributes.len() > 200 || catalog.categories.len() > 500 { return Err(AppError::invalid("errors.invalid")); }
    let (mut brands, mut categories, mut items, mut variants) = (0, 0, 0, 0);
    let mut brand = |connection: &Connection, name: &str| -> Result<i64> {
        common::text(name, 100)?;
        if let Some(id) = find(connection, "SELECT id FROM brands WHERE name=?", name)? { return Ok(id); }
        connection.execute("INSERT INTO brands(name) VALUES(?)", [name.trim()])?;
        brands += 1;
        Ok(connection.last_insert_rowid())
    };
    for name in &catalog.brands { brand(connection, name)?; }
    for (position, attribute) in catalog.attributes.iter().enumerate() {
        let id = find(connection, "SELECT id FROM attributes WHERE name=?", &attribute.name)?;
        let id = save_attribute(connection, id, &attribute.name, &attribute.unit, position as i64, &attribute.values, false)?;
        // Never changes a dimension the shop already chose.
        let chosen: bool = connection.query_row("SELECT dimension!='' FROM attributes WHERE id=?", [id], |row| row.get(0))?;
        if !attribute.dimension.is_empty() && !chosen { set_dimension(connection, id, &attribute.dimension)?; }
    }
    for category in &catalog.categories {
        common::text(&category.name, 100)?;
        formula(&category.qty_formula)?;
        let category_id = match find(connection, "SELECT id FROM categories WHERE name=?", &category.name)? {
            Some(id) => {
                connection.execute("UPDATE categories SET unit=CASE WHEN unit='' THEN ? ELSE unit END, qty_formula=CASE WHEN qty_formula='' THEN ? ELSE qty_formula END WHERE id=?", params![unit_code(&category.unit, &category.qty_formula), category.qty_formula.trim(), id])?;
                id
            }
            None => {
                connection.execute("INSERT INTO categories(name,unit,qty_formula) VALUES(?,?,?)", params![category.name.trim(), unit_code(&category.unit, &category.qty_formula), category.qty_formula.trim()])?;
                categories += 1;
                connection.last_insert_rowid()
            }
        };
        for item in &category.items {
            common::text(&item.name, 300)?;
            let unit = unit_code(item.unit.as_deref().unwrap_or(&category.unit), &category.qty_formula);
            let parent = match connection.query_row("SELECT id FROM products WHERE name=? AND parent_id IS NULL", [item.name.trim()], |row| row.get::<_, i64>(0)).optional()? {
                Some(id) => id,
                None => {
                    let tax: i64 = connection.query_row("SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM settings WHERE key='products.defaultTax'),0)", [], |row| row.get(0))?;
                    connection.execute("INSERT INTO products(sku,name,unit,tax_rate,cost,min_stock,active,category_id) VALUES(?,?,?,?,0,0,1,?)", params![next_sku(connection)?, item.name.trim(), unit, money::rate(tax).unwrap_or(0), category_id])?;
                    items += 1;
                    connection.last_insert_rowid()
                }
            };
            let mut axes = Vec::new();
            for axis in &item.attributes {
                let id = match find(connection, "SELECT id FROM attributes WHERE name=?", &axis.attribute)? {
                    Some(id) => id,
                    None => save_attribute(connection, None, &axis.attribute, "", 0, &[], false)?,
                };
                save_attribute_values(connection, id, &axis.values)?;
                axes.push(Axis { attribute_id: id, values: axis.values.clone() });
            }
            let brand_ids = item.brands.iter().map(|name| brand(connection, name)).collect::<Result<Vec<_>>>()?;
            if !axes.is_empty() || !brand_ids.is_empty() { variants += generate(connection, parent, &axes, &brand_ids)?; }
        }
    }
    Ok(json!({ "brands": brands, "categories": categories, "items": items, "variants": variants }))
}

fn save_attribute_values(connection: &Connection, id: i64, values: &[String]) -> Result<()> {
    let start: i64 = connection.query_row("SELECT COALESCE(MAX(position)+1,0) FROM attribute_values WHERE attribute_id=?", [id], |row| row.get(0))?;
    for (index, value) in values.iter().enumerate() {
        common::text(value, 100)?;
        connection.execute("INSERT OR IGNORE INTO attribute_values(attribute_id,value,position) VALUES(?,?,?)", params![id, value.trim(), start + index as i64])?;
    }
    Ok(())
}
