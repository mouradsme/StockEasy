use crate::error::{AppError, Result};
use crate::money::{integer, MAX_SAFE};
use chrono::{Local, NaiveDate};
use rusqlite::{types::ValueRef, Connection, Params};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{Map, Value};

pub fn now() -> String { Local::now().format("%Y-%m-%d %H:%M:%S").to_string() }
pub fn today() -> String { Local::now().format("%Y-%m-%d").to_string() }
pub fn date(value: &str) -> Result<NaiveDate> {
    if value.len() != 10 { return Err(AppError::invalid("errors.invalidDate")); }
    let parsed = NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| AppError::invalid("errors.invalidDate"))?;
    if parsed.format("%Y-%m-%d").to_string() != value { return Err(AppError::invalid("errors.invalidDate")); }
    Ok(parsed)
}
pub fn text(value: &str, max: usize) -> Result<()> {
    if value.trim().is_empty() || value.len() > max || value.contains('\0') { return Err(AppError::invalid("errors.invalid")); }
    Ok(())
}
pub fn language(value: &str) -> Result<()> {
    if !["fr", "en", "ar"].contains(&value) { return Err(AppError::invalid("errors.invalidLanguage")); }
    Ok(())
}
pub fn kind(value: &str) -> Result<()> {
    if !["ticket", "delivery", "invoice", "credit", "receipt"].contains(&value) { return Err(AppError::invalid("errors.invalidKind")); }
    Ok(())
}
pub fn method(value: &str) -> Result<()> {
    if !["cash", "card", "transfer", "cheque", "other"].contains(&value) { return Err(AppError::invalid("errors.invalidPaymentMethod")); }
    Ok(())
}
pub fn decode<T: DeserializeOwned>(value: &Value) -> Result<T> { Ok(serde_json::from_value(value.clone())?) }
pub fn encode<T: Serialize>(value: T) -> Result<Value> { Ok(serde_json::to_value(value)?) }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Id { pub id: i64 }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionId { pub session_id: i64 }

pub fn id(payload: &Value) -> Result<i64> { crate::money::positive(decode::<Id>(payload)?.id) }

pub fn check_numbers(value: &Value) -> Result<()> {
    match value {
        Value::Number(number) => {
            if let Some(number) = number.as_i64() { integer(number as i128)?; }
            else if let Some(number) = number.as_u64() { integer(number as i128)?; }
            else if number.as_f64().map_or(true, |number| !number.is_finite() || number.abs() > MAX_SAFE as f64) { return Err(AppError::invalid("errors.overflow")); }
            else if number.as_f64().is_some_and(|number| number.fract() != 0.0) { return Err(AppError::invalid("errors.invalid")); }
        }
        Value::Array(values) => for value in values { check_numbers(value)?; },
        Value::Object(values) => for value in values.values() { check_numbers(value)?; },
        _ => {}
    }
    Ok(())
}

pub fn rows<P: Params>(connection: &Connection, sql: &str, params: P) -> Result<Vec<Value>> {
    let mut statement = connection.prepare(sql)?;
    let names: Vec<String> = statement.column_names().iter().map(|name| name.to_string()).collect();
    let mut cursor = statement.query(params)?;
    let mut output = Vec::new();
    while let Some(row) = cursor.next()? {
        let mut object = Map::new();
        for (index, name) in names.iter().enumerate() {
            let value = match row.get_ref(index)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(value) => { integer(value as i128)?; Value::from(value) }
                ValueRef::Real(_) | ValueRef::Blob(_) => return Err(AppError::internal()),
                ValueRef::Text(value) => Value::String(String::from_utf8(value.to_vec()).map_err(|_| AppError::internal())?),
            };
            object.insert(name.clone(), value);
        }
        output.push(Value::Object(object));
    }
    Ok(output)
}

pub fn changed(count: usize) -> Result<()> {
    if count == 0 { return Err(AppError::missing()); }
    Ok(())
}

pub fn default_limit() -> i64 { 50 }

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    #[serde(default)] pub query: String,
    #[serde(default = "default_limit")] pub limit: i64,
    #[serde(default)] pub offset: i64,
}

pub fn page(limit: i64, offset: i64) -> Result<()> {
    if !(1..=500).contains(&limit) || !(0..=MAX_SAFE).contains(&offset) { return Err(AppError::invalid("errors.invalidPage")); }
    Ok(())
}

pub fn period(from: &Option<String>, to: &Option<String>) -> Result<()> {
    if let Some(from) = from { date(from)?; }
    if let Some(to) = to { date(to)?; }
    if let (Some(from), Some(to)) = (from, to) { if from > to { return Err(AppError::invalid("errors.invalidDate")); } }
    Ok(())
}