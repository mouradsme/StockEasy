use crate::{common, error::{AppError, Result}};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub fn get(connection: &Connection) -> Result<BTreeMap<String, String>> {
    let mut statement = connection.prepare("SELECT key,value FROM settings ORDER BY key")?;
    let values = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok(values)
}

pub fn flag(connection: &Connection, key: &str) -> Result<bool> {
    Ok(connection.query_row("SELECT value FROM settings WHERE key=?", [key], |row| row.get::<_, String>(0))? == "1")
}

pub fn handle(connection: &Connection, command: &str, payload: &Value) -> Result<Value> {
    if command == "get_settings" { return common::encode(get(connection)?); }
    #[derive(Deserialize)] struct Input { values: BTreeMap<String, String> }
    let input: Input = common::decode(payload)?;
    let mut settings = get(connection)?;
    for (key, value) in &input.values {
        if !settings.contains_key(key) || value.len() > 10_000 || value.contains('\0') { return Err(AppError::invalid("errors.invalidSetting")); }
        match key.as_str() {
            "stock.lowThreshold" => if value.parse::<i64>().map_or(true, |number| !(0..=9_007_199_254_740_991).contains(&number)) { return Err(AppError::invalid("errors.invalidSetting")); },
            "products.defaultTax" => if value.parse::<i64>().map_or(true, |number| !(0..=10_000).contains(&number)) { return Err(AppError::invalid("errors.invalidSetting")); },
            "customers.reminderDays" => if value.parse::<i64>().map_or(true, |number| !(1..=3650).contains(&number)) { return Err(AppError::invalid("errors.invalidSetting")); },
            "pos.measureDecimals" => if value.parse::<u8>().map_or(true, |number| number > 9) { return Err(AppError::invalid("errors.invalidSetting")); },
            "stock.allowNegative" | "registers.blindClose" | "pos.autoPrint" | "products.useBarcodes" | "registers.auto" | "printing.direct" | "setup.wizardDone" => if value != "0" && value != "1" { return Err(AppError::invalid("errors.invalidSetting")); },
            "cursor.size" => if !["system", "normal", "large", "xlarge"].contains(&value.as_str()) { return Err(AppError::invalid("errors.invalidSetting")); },
            "cursor.color" => if !["orange", "black", "white", "red", "blue", "lime"].contains(&value.as_str()) { return Err(AppError::invalid("errors.invalidSetting")); },
            "currency.decimals" => {
                if !["0", "1", "2", "3", "4"].contains(&value.as_str()) { return Err(AppError::invalid("errors.invalidSetting")); }
                let count: i64 = connection.query_row("SELECT (SELECT COUNT(*) FROM products)+(SELECT COUNT(*) FROM documents)+(SELECT COUNT(*) FROM register_sessions)", [], |row| row.get(0))?;
                if count > 0 && settings.get(key) != Some(value) { return Err(AppError::conflict("errors.currencyLocked")); }
            }
            key if key.starts_with("numbering.") => {
                common::text(value, 24)?;
                if !value.chars().all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_') { return Err(AppError::invalid("errors.invalidSetting")); }
            }
            "currency.code" | "currency.symbol" => common::text(value, 16)?,
            // Sign-in is turned on and off with set_login_required, which needs users.manage.
            key if key.starts_with("auth.") => if settings.get(key) != Some(value) { return Err(AppError::denied("users.manage")); },
            "printing.ticketPrinter" | "printing.documentPrinter" => if value.chars().count() > 300 { return Err(AppError::invalid("errors.invalidSetting")); },
            _ => {}
        }
        settings.insert(key.clone(), value.clone());
    }
    let mut prefixes = HashSet::new();
    for (key, value) in &settings {
        if key.starts_with("numbering.") && !prefixes.insert(value.clone()) { return Err(AppError::conflict("errors.duplicatePrefix")); }
    }
    for (key, value) in input.values { connection.execute("UPDATE settings SET value=? WHERE key=?", params![value, key])?; }
    Ok(Value::Null)
}