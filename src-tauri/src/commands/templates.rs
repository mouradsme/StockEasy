use crate::{common, error::{AppError, Result}};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

fn kind(value: &str) -> Result<()> { if value == "zreport" { Ok(()) } else { common::kind(value) } }

fn ensure_default(connection: &Connection, kind: &str) -> Result<()> {
    connection.execute("UPDATE print_templates SET is_default=1 WHERE id=(SELECT MIN(id) FROM print_templates WHERE kind=?1) AND NOT EXISTS(SELECT 1 FROM print_templates WHERE kind=?1 AND is_default=1)", [kind])?;
    Ok(())
}

pub fn handle(connection: &Connection, command: &str, payload: &Value) -> Result<Value> {
    match command {
        "list_templates" => {
            #[derive(Deserialize)] struct Input { kind: Option<String> }
            let input: Input = common::decode(payload)?;
            if let Some(value) = &input.kind { kind(value)?; }
            let mut rows = common::rows(connection, "SELECT id,kind,name,language,body,is_default AS isDefault FROM print_templates WHERE (?1 IS NULL OR kind=?1) ORDER BY kind,name,id", [input.kind])?;
            for row in &mut rows {
                row["isDefault"] = json!(row["isDefault"] == 1);
                row["body"] = serde_json::from_str(row["body"].as_str().ok_or_else(AppError::internal)?)?;
            }
            Ok(json!(rows))
        }
        "save_template" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { id: Option<i64>, kind: String, name: String, language: String, body: Value, is_default: bool }
            let input: Input = common::decode(payload)?;
            kind(&input.kind)?;
            common::language(&input.language)?;
            common::text(&input.name, 200)?;
            let body = serde_json::to_string(&input.body)?;
            if !input.body.is_object() || !input.body.get("blocks").is_some_and(|blocks| blocks.as_array().is_some_and(|blocks| blocks.len() <= 500)) || body.len() > 524_288 {
                return Err(AppError::invalid("errors.invalidTemplate"));
            }
            let old_kind = input.id.map(|id| connection.query_row("SELECT kind FROM print_templates WHERE id=?", [id], |row| row.get::<_, String>(0))).transpose()?;
            if input.is_default { connection.execute("UPDATE print_templates SET is_default=0 WHERE kind=?", [&input.kind])?; }
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE print_templates SET kind=?,name=?,language=?,body=?,is_default=? WHERE id=?", params![input.kind, input.name.trim(), input.language, body, input.is_default, id])?)?; id
            } else {
                connection.execute("INSERT INTO print_templates(kind,name,language,body,is_default) VALUES(?,?,?,?,?)", params![input.kind, input.name.trim(), input.language, body, input.is_default])?;
                connection.last_insert_rowid()
            };
            ensure_default(connection, &input.kind)?;
            if let Some(old_kind) = old_kind { ensure_default(connection, &old_kind)?; }
            Ok(json!({ "id": id }))
        }
        "delete_template" => {
            let id = common::id(payload)?;
            let kind: Option<String> = connection.query_row("SELECT kind FROM print_templates WHERE id=?", [id], |row| row.get(0)).optional()?;
            let kind = kind.ok_or_else(AppError::missing)?;
            connection.execute("DELETE FROM print_templates WHERE id=?", [id])?;
            ensure_default(connection, &kind)?;
            Ok(Value::Null)
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}