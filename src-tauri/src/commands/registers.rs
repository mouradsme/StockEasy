use crate::{common, error::{AppError, Result}, models::{OpenSession, Register, Session}, money, permissions};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn current(connection: &Connection, register_id: i64) -> Result<Option<OpenSession>> {
    Ok(connection.query_row("SELECT id,register_id,user_id,opening_float,opened_at FROM register_sessions WHERE register_id=? AND closed_at IS NULL", [register_id], |row| Ok(OpenSession { id: row.get(0)?, register_id: row.get(1)?, user_id: row.get(2)?, opening_float: row.get(3)?, opened_at: row.get(4)? })).optional()?)
}

pub fn owned(connection: &Connection, session_id: i64, user: &Session, must_be_open: bool) -> Result<()> {
    let (owner, closed): (i64, Option<String>) = connection.query_row("SELECT user_id,closed_at FROM register_sessions WHERE id=?", [session_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    if owner != user.user_id && !auto(connection)? && !permissions::has(user, "registers.manage") { return Err(AppError::denied("registers.manage")); }
    if must_be_open && closed.is_some() { return Err(AppError::conflict("errors.registerClosed")); }
    Ok(())
}

/// Automatic till: the drawer is shared and the app opens and closes it by itself.
pub fn auto(connection: &Connection) -> Result<bool> { super::settings::flag(connection, "registers.auto") }

/// Returns today's open session of the default till, creating the till, closing yesterday's session
/// (counted = expected, carried over as today's float) and opening today's one as needed.
pub fn ensure(connection: &Connection, user: &Session) -> Result<i64> {
    let register_id: i64 = match connection.query_row("SELECT id FROM registers WHERE active=1 ORDER BY is_default DESC,id LIMIT 1", [], |row| row.get(0)).optional()? {
        Some(id) => id,
        None => {
            let first: bool = connection.query_row("SELECT NOT EXISTS(SELECT 1 FROM registers WHERE is_default=1)", [], |row| row.get(0))?;
            let mut name = String::from("Caisse");
            let mut index = 1;
            while connection.query_row("SELECT EXISTS(SELECT 1 FROM registers WHERE name=?)", [&name], |row| row.get::<_, bool>(0))? { index += 1; name = format!("Caisse {index}"); }
            connection.execute("INSERT INTO registers(name,active,is_default) VALUES(?,1,?)", params![name, first])?;
            connection.last_insert_rowid()
        }
    };
    let today = common::today();
    let float = match current(connection, register_id)? {
        Some(open) if open.opened_at.get(..10) == Some(today.as_str()) => return Ok(open.id),
        Some(open) => {
            let expected = expected(connection, open.id)?;
            connection.execute("UPDATE register_sessions SET closed_at=?,closed_by=?,expected_cash=?,counted_cash=?,difference=0,note='auto' WHERE id=? AND closed_at IS NULL", params![common::now(), user.user_id, expected, expected, open.id])?;
            expected.max(0)
        }
        None => connection.query_row("SELECT COALESCE(counted_cash,expected_cash,0) FROM register_sessions WHERE register_id=? ORDER BY id DESC LIMIT 1", [register_id], |row| row.get::<_, i64>(0)).optional()?.unwrap_or(0).max(0),
    };
    connection.execute("INSERT INTO register_sessions(register_id,user_id,opening_float,opened_at) VALUES(?,?,?,?)", params![register_id, user.user_id, float, common::now()])?;
    Ok(connection.last_insert_rowid())
}

/// The session money should go to: today's automatic session, or the given one once checked.
pub fn resolve(connection: &Connection, session_id: i64, user: &Session) -> Result<i64> {
    if auto(connection)? { return ensure(connection, user); }
    owned(connection, session_id, user, true)?;
    Ok(session_id)
}

/// The till a payment goes to, if any. There is none in the no-registers build, whatever the screen sent.
pub fn drawer(connection: &Connection, session_id: Option<i64>, user: &Session) -> Result<Option<i64>> {
    if user.no_registers { return Ok(None); }
    session_id.map(|id| resolve(connection, id, user)).transpose()
}

/// As `drawer`, for counter sales and refunds, which cannot happen without a till where there are tills.
pub fn counter(connection: &Connection, session_id: Option<i64>, user: &Session) -> Result<Option<i64>> {
    if session_id.is_none() && !user.no_registers { return Err(AppError::invalid("errors.invalid")); }
    drawer(connection, session_id, user)
}

pub fn expected(connection: &Connection, session_id: i64) -> Result<i64> {
    let opening: i64 = connection.query_row("SELECT opening_float FROM register_sessions WHERE id=?", [session_id], |row| row.get(0))?;
    let mut statement = connection.prepare("SELECT amount FROM payments WHERE session_id=?1 AND method='cash' UNION ALL SELECT CASE kind WHEN 'in' THEN amount ELSE -amount END FROM cash_movements WHERE session_id=?1")?;
    let amounts = statement.query_map([session_id], |row| row.get::<_, i64>(0))?;
    let mut total = opening;
    for amount in amounts { total = money::add(total, amount?)?; }
    Ok(total)
}

pub fn cash_available(connection: &Connection, session_id: i64, amount: i64) -> Result<()> {
    if expected(connection, session_id)? < amount { return Err(AppError::conflict("errors.insufficientCash")); }
    Ok(())
}

fn report(connection: &Connection, session_id: i64, user: &Session) -> Result<Value> {
    owned(connection, session_id, user, false)?;
    let mut session = common::rows(connection, "SELECT id,register_id AS registerId,user_id AS userId,opening_float AS openingFloat,opened_at AS openedAt,closed_at AS closedAt,closed_by AS closedBy,expected_cash AS expectedCash,counted_cash AS countedCash,difference,note FROM register_sessions WHERE id=?", [session_id])?.pop().ok_or_else(AppError::missing)?;
    if session["closedAt"].is_null() && super::settings::flag(connection, "registers.blindClose")? && !permissions::has(user, "registers.manage") {
        return Err(AppError::denied("errors.blindClose"));
    }
    let expected = if session["closedAt"].is_null() { expected(connection, session_id)? } else { session["expectedCash"].as_i64().ok_or_else(AppError::internal)? };
    session["expectedCash"] = json!(expected);
    let payments = common::rows(connection, "SELECT method,SUM(amount) AS amount FROM payments WHERE session_id=? GROUP BY method ORDER BY method", [session_id])?;
    let cash_movements = common::rows(connection, "SELECT id,kind,amount,reason,user_id AS userId,created_at AS createdAt FROM cash_movements WHERE session_id=? ORDER BY id", [session_id])?;
    let sales = common::rows(connection, "SELECT COUNT(*) AS count,COALESCE(SUM(total_ht),0) AS totalHt,COALESCE(SUM(total_tax),0) AS totalTax,COALESCE(SUM(total_ttc),0) AS totalTtc FROM documents WHERE session_id=? AND kind='ticket' AND status='validated'", [session_id])?.pop().ok_or_else(AppError::internal)?;
    let refunds = common::rows(connection, "SELECT COUNT(*) AS count,COALESCE(SUM(total_ht),0) AS totalHt,COALESCE(SUM(total_tax),0) AS totalTax,COALESCE(SUM(total_ttc),0) AS totalTtc FROM documents WHERE session_id=? AND kind='credit' AND status='validated'", [session_id])?.pop().ok_or_else(AppError::internal)?;
    Ok(json!({ "expected": expected, "counted": session["countedCash"], "difference": session["difference"], "session": session, "payments": payments, "cashMovements": cash_movements, "sales": sales, "refunds": refunds }))
}

pub fn handle(connection: &Connection, command: &str, payload: &Value, user: &Session) -> Result<Value> {
    match command {
        "list_registers" => {
            let mut statement = connection.prepare("SELECT id,name,active,is_default FROM registers ORDER BY is_default DESC,name,id")?;
            let mut registers = statement.query_map([], |row| Ok(Register { id: row.get(0)?, name: row.get(1)?, active: row.get(2)?, is_default: row.get(3)?, open_session: None }))?.collect::<rusqlite::Result<Vec<_>>>()?;
            for register in &mut registers { register.open_session = current(connection, register.id)?; }
            common::encode(registers)
        }
        "register_ensure" => {
            if !auto(connection)? { return Err(AppError::conflict("errors.registerManual")); }
            let id = ensure(connection, user)?;
            let register_id: i64 = connection.query_row("SELECT register_id FROM register_sessions WHERE id=?", [id], |row| row.get(0))?;
            common::encode(current(connection, register_id)?)
        }
        "register_current" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Input { register_id: i64 }
            let input: Input = common::decode(payload)?;
            connection.query_row("SELECT id FROM registers WHERE id=?", [input.register_id], |row| row.get::<_, i64>(0))?;
            common::encode(current(connection, input.register_id)?)
        }
        "save_register" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Input { id: Option<i64>, name: String, active: bool, #[serde(default)] is_default: bool }
            let input: Input = common::decode(payload)?;
            common::text(&input.name, 100)?;
            if input.is_default && !input.active { return Err(AppError::conflict("errors.defaultRegister")); }
            let id = if let Some(id) = input.id {
                let was_default: bool = connection.query_row("SELECT is_default FROM registers WHERE id=?", [id], |row| row.get(0))?;
                if was_default && !input.active { return Err(AppError::conflict("errors.defaultRegister")); }
                if !input.active && current(connection, id)?.is_some() { return Err(AppError::conflict("errors.registerOpen")); }
                if input.is_default { connection.execute("UPDATE registers SET is_default=0 WHERE id!=?", [id])?; }
                common::changed(connection.execute("UPDATE registers SET name=?,active=?,is_default=MAX(is_default,?) WHERE id=?", params![input.name.trim(), input.active, input.is_default, id])?)?; id
            } else {
                if input.is_default { connection.execute("UPDATE registers SET is_default=0", [])?; }
                let first: bool = connection.query_row("SELECT NOT EXISTS(SELECT 1 FROM registers WHERE is_default=1)", [], |row| row.get(0))?;
                connection.execute("INSERT INTO registers(name,active,is_default) VALUES(?,?,?)", params![input.name.trim(), input.active, input.is_default || first])?; connection.last_insert_rowid()
            };
            Ok(json!({ "id": id }))
        }
        "delete_register" => {
            let id = common::id(payload)?;
            let is_default: bool = connection.query_row("SELECT is_default FROM registers WHERE id=?", [id], |row| row.get(0))?;
            if is_default { return Err(AppError::conflict("errors.defaultRegister")); }
            let used: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM register_sessions WHERE register_id=?)", [id], |row| row.get(0))?;
            if used { return Err(AppError::conflict("errors.registerInUse")); }
            common::changed(connection.execute("DELETE FROM registers WHERE id=?", [id])?)?;
            Ok(Value::Null)
        }
        "register_open" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Input { register_id: i64, opening_float: i64 }
            let input: Input = common::decode(payload)?;
            money::nonnegative(input.opening_float)?;
            let active: bool = connection.query_row("SELECT active FROM registers WHERE id=?", [input.register_id], |row| row.get(0))?;
            if !active { return Err(AppError::conflict("errors.inactiveRegister")); }
            if current(connection, input.register_id)?.is_some() { return Err(AppError::conflict("errors.registerOpen")); }
            connection.execute("INSERT INTO register_sessions(register_id,user_id,opening_float,opened_at) VALUES(?,?,?,?)", params![input.register_id, user.user_id, input.opening_float, common::now()])?;
            Ok(json!({ "sessionId": connection.last_insert_rowid() }))
        }
        "cash_move" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Input { session_id: i64, kind: String, amount: i64, reason: String }
            let mut input: Input = common::decode(payload)?;
            input.session_id = resolve(connection, input.session_id, user)?;
            money::positive(input.amount)?;
            common::text(&input.reason, 2000)?;
            if input.kind != "in" && input.kind != "out" { return Err(AppError::invalid("errors.invalid")); }
            if input.kind == "out" { cash_available(connection, input.session_id, input.amount)?; }
            else { money::add(expected(connection, input.session_id)?, input.amount)?; }
            connection.execute("INSERT INTO cash_movements(session_id,kind,amount,reason,user_id,created_at) VALUES(?,?,?,?,?,?)", params![input.session_id, input.kind, input.amount, input.reason, user.user_id, common::now()])?;
            Ok(json!({ "id": connection.last_insert_rowid() }))
        }
        "register_close" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct Input { session_id: i64, counted_cash: i64, #[serde(default)] note: String }
            let input: Input = common::decode(payload)?;
            owned(connection, input.session_id, user, true)?;
            money::nonnegative(input.counted_cash)?;
            if input.note.len() > 10_000 { return Err(AppError::invalid("errors.invalid")); }
            let expected = expected(connection, input.session_id)?;
            let difference = money::integer(input.counted_cash as i128 - expected as i128)?;
            connection.execute("UPDATE register_sessions SET closed_at=?,closed_by=?,expected_cash=?,counted_cash=?,difference=?,note=? WHERE id=? AND closed_at IS NULL", params![common::now(), user.user_id, expected, input.counted_cash, difference, input.note, input.session_id])?;
            Ok(json!({ "expected": expected, "counted": input.counted_cash, "difference": difference }))
        }
        "register_report" => report(connection, common::decode::<common::SessionId>(payload)?.session_id, user),
        "register_sessions" => {
            #[derive(Deserialize)] #[serde(rename_all = "camelCase")]
            struct Input { register_id: Option<i64>, from: Option<String>, to: Option<String>, #[serde(flatten)] page: common::Page }
            let input: Input = common::decode(payload)?;
            common::period(&input.from, &input.to)?;
            common::page(input.page.limit, input.page.offset)?;
            let filter = "FROM register_sessions WHERE (?1 IS NULL OR register_id=?1) AND (?2 IS NULL OR substr(opened_at,1,10)>=?2) AND (?3 IS NULL OR substr(opened_at,1,10)<=?3)";
            let total: i64 = connection.query_row(&format!("SELECT COUNT(*) {filter}"), params![input.register_id, input.from, input.to], |row| row.get(0))?;
            let rows = common::rows(connection, &format!("SELECT id,register_id AS registerId,user_id AS userId,opening_float AS openingFloat,opened_at AS openedAt,closed_at AS closedAt,expected_cash AS expectedCash,counted_cash AS countedCash,difference,note {filter} ORDER BY id DESC LIMIT ?4 OFFSET ?5"), params![input.register_id, input.from, input.to, input.page.limit, input.page.offset])?;
            Ok(json!({ "rows": rows, "total": total }))
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}