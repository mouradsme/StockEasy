use crate::{common, error::{AppError, Result}};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

const COLUMNS: &str = "id,name,phone,email,address,nif,nis,rc,ai,price_level_id AS priceLevelId,active";

pub fn get(connection: &Connection, id: i64) -> Result<Value> {
    let mut rows = common::rows(connection, &format!("SELECT {COLUMNS} FROM customers WHERE id=?"), [id])?;
    let mut row = rows.pop().ok_or_else(AppError::missing)?;
    row["active"] = json!(row["active"] == 1);
    Ok(row)
}

pub fn handle(connection: &Connection, command: &str, payload: &Value) -> Result<Value> {
    if command == "get_customer" { return get(connection, common::id(payload)?); }
    if command == "list_customers" {
        let input: common::Page = common::decode(payload)?;
        common::page(input.limit, input.offset)?;
        let query = format!("%{}%", input.query);
        let total: i64 = connection.query_row("SELECT COUNT(*) FROM customers WHERE name LIKE ?1 OR phone LIKE ?1 OR email LIKE ?1", [&query], |row| row.get(0))?;
        let mut rows = common::rows(connection, &format!("SELECT {COLUMNS} FROM customers WHERE name LIKE ?1 OR phone LIKE ?1 OR email LIKE ?1 ORDER BY name,id LIMIT ?2 OFFSET ?3"), params![query, input.limit, input.offset])?;
        for row in &mut rows { row["active"] = json!(row["active"] == 1); }
        return Ok(json!({ "rows": rows, "total": total }));
    }
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Input {
        id: Option<i64>, name: String, #[serde(default)] phone: String, #[serde(default)] email: String,
        #[serde(default)] address: String, #[serde(default)] nif: String, #[serde(default)] nis: String,
        #[serde(default)] rc: String, #[serde(default)] ai: String, price_level_id: Option<i64>, active: Option<bool>,
    }
    let input: Input = common::decode(payload)?;
    common::text(&input.name, 300)?;
    for value in [&input.phone, &input.email, &input.address, &input.nif, &input.nis, &input.rc, &input.ai] {
        if value.len() > 2000 || value.contains('\0') { return Err(AppError::invalid("errors.invalid")); }
    }
    let id = if let Some(id) = input.id {
        common::changed(connection.execute("UPDATE customers SET name=?,phone=?,email=?,address=?,nif=?,nis=?,rc=?,ai=?,price_level_id=?,active=? WHERE id=?", params![input.name.trim(), input.phone, input.email, input.address, input.nif, input.nis, input.rc, input.ai, input.price_level_id, input.active.unwrap_or(true), id])?)?; id
    } else {
        connection.execute("INSERT INTO customers(name,phone,email,address,nif,nis,rc,ai,price_level_id,active) VALUES(?,?,?,?,?,?,?,?,?,?)", params![input.name.trim(), input.phone, input.email, input.address, input.nif, input.nis, input.rc, input.ai, input.price_level_id, input.active.unwrap_or(true)])?;
        connection.last_insert_rowid()
    };
    Ok(json!({ "id": id }))
}