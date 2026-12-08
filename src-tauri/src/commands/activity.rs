use crate::{common, error::Result};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn record(connection: &Connection, user_id: Option<i64>, action: &str, entity_id: Option<i64>) -> Result<()> {
    connection.execute("INSERT INTO activity_log(user_id,action,entity_type,entity_id,created_at) VALUES(?,?,?,?,?)", params![user_id, action, action.split('_').last(), entity_id, common::now()])?;
    Ok(())
}

pub fn list(connection: &Connection, payload: &Value) -> Result<Value> {
    #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
    struct Input { from: Option<String>, to: Option<String>, user_id: Option<i64>, #[serde(flatten)] page: common::Page }
    let input: Input = common::decode(payload)?;
    common::period(&input.from, &input.to)?;
    common::page(input.page.limit, input.page.offset)?;
    let filter = "FROM activity_log a LEFT JOIN users u ON u.id=a.user_id WHERE (?1 IS NULL OR substr(a.created_at,1,10)>=?1) AND (?2 IS NULL OR substr(a.created_at,1,10)<=?2) AND (?3 IS NULL OR a.user_id=?3)";
    let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![input.from, input.to, input.user_id], |row| row.get(0))?;
    let rows = common::rows(connection, &format!("SELECT a.id,a.user_id AS userId,u.display_name AS displayName,a.action,a.entity_type AS entityType,a.entity_id AS entityId,a.details,a.created_at AS createdAt {filter} ORDER BY a.id DESC LIMIT ?4 OFFSET ?5"), params![input.from, input.to, input.user_id, input.page.limit, input.page.offset])?;
    Ok(json!({ "rows": rows, "total": total }))
}