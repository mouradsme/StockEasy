use crate::{common, error::{AppError, Result}, models::Session, permissions};
use argon2::{password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use rand_core::OsRng;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

pub fn load_session(connection: &Connection, id: Option<i64>) -> Result<Option<Session>> {
    let Some(id) = id else { return Ok(None); };
    let mut session = connection.query_row(
        "SELECT u.id,u.username,u.display_name,u.role_id,r.is_admin,u.language FROM users u JOIN roles r ON r.id=u.role_id WHERE u.id=? AND u.active=1",
        [id], |row| Ok(Session { user_id: row.get(0)?, username: row.get(1)?, display_name: row.get(2)?, role_id: row.get(3)?, is_admin: row.get(4)?, language: row.get(5)?, permissions: vec![], no_registers: false }),
    ).optional()?;
    if let Some(session) = &mut session {
        if session.is_admin { session.permissions = permissions::ALL.iter().map(|permission| permission.to_string()).collect(); }
        else {
            let mut statement = connection.prepare("SELECT permission FROM role_permissions WHERE role_id=? ORDER BY permission")?;
            session.permissions = statement.query_map([session.role_id], |row| row.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
            session.permissions.retain(|permission| permissions::ALL.contains(&permission.as_str()));
        }
    }
    Ok(session)
}

fn hash(password: &str) -> Result<String> {
    if password.len() < 8 || password.len() > 1024 { return Err(AppError::invalid("errors.passwordLength")); }
    Argon2::default().hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|hash| hash.to_string()).map_err(|_| AppError::internal())
}

/// Whether the app opens without sign-in, and the account it opens into.
pub fn auto_user(connection: &Connection) -> Result<Option<i64>> {
    let setting = |key: &str| connection.query_row("SELECT value FROM settings WHERE key=?", [key], |row| row.get::<_, String>(0)).optional();
    if setting("auth.required")?.as_deref() != Some("0") { return Ok(None); }
    let Some(id) = setting("auth.ownerId")?.and_then(|value| value.parse::<i64>().ok()) else { return Ok(None); };
    let active: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM users WHERE id=? AND active=1)", [id], |row| row.get(0))?;
    Ok(active.then_some(id))
}

/// The account the no-login build works in: the recorded owner if it is an active administrator,
/// otherwise the first active administrator (nobody can sign out of a limited account there).
pub fn owner(connection: &Connection) -> Result<Option<i64>> {
    Ok(connection.query_row(
        "SELECT u.id FROM users u JOIN roles r ON r.id=u.role_id WHERE u.active=1 AND r.is_admin=1
         ORDER BY u.id!=COALESCE((SELECT CAST(value AS INTEGER) FROM settings WHERE key='auth.ownerId'),0), u.id LIMIT 1",
        [], |row| row.get(0),
    ).optional()?)
}

fn verify(password: &str, encoded: &str) -> Result<()> {
    // An account created for the no-sign-in mode has no password and can never be signed into.
    if encoded.is_empty() { return Err(AppError::new("unauthenticated", "errors.invalidCredentials")); }
    if password.len() > 1024 { return Err(AppError::new("unauthenticated", "errors.invalidCredentials")); }
    let parsed = PasswordHash::new(encoded).map_err(|_| AppError::internal())?;
    Argon2::default().verify_password(password.as_bytes(), &parsed)
        .map_err(|_| AppError::new("unauthenticated", "errors.invalidCredentials"))
}

fn protect_admin(connection: &Connection) -> Result<()> {
    let count: i64 = connection.query_row("SELECT COUNT(*) FROM users u JOIN roles r ON r.id=u.role_id WHERE u.active=1 AND r.is_admin=1", [], |row| row.get(0))?;
    if count == 0 { return Err(AppError::conflict("errors.lastAdmin")); }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    username: String, display_name: String, #[serde(default)] password: String, language: String,
    /// false: no sign-in, the app opens straight into this account.
    #[serde(default = "yes")] require_login: bool,
    admin_role: String, cashier_role: String, price_levels: Vec<String>, register_name: String,
}

fn yes() -> bool { true }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Login { username: String, password: String }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserInput {
    id: Option<i64>, username: String, display_name: String, role_id: i64, active: bool, password: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RoleInput { id: Option<i64>, name: String, permissions: Vec<String> }

pub fn handle(connection: &Connection, command: &str, payload: &Value, session: Option<&Session>, next_session: &mut Option<i64>) -> Result<Value> {
    match command {
        "setup_status" => {
            let count: i64 = connection.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
            Ok(json!({ "needsAdmin": count == 0, "loginRequired": auto_user(connection)?.is_none() }))
        }
        // Names shown in the sign-in dropdown: active accounts only, nothing secret.
        "list_login_users" => Ok(json!(common::rows(connection, "SELECT username,display_name AS displayName FROM users WHERE active=1 ORDER BY display_name COLLATE NOCASE,username", [])?)),
        "create_first_admin" => {
            let count: i64 = connection.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?;
            if count != 0 { return Err(AppError::conflict("errors.alreadySetup")); }
            let input: Setup = common::decode(payload)?;
            common::text(&input.username, 100)?;
            common::text(&input.display_name, 200)?;
            common::text(&input.admin_role, 100)?;
            common::text(&input.cashier_role, 100)?;
            common::text(&input.register_name, 100)?;
            common::language(&input.language)?;
            if input.price_levels.is_empty() || input.price_levels.len() > 50 { return Err(AppError::invalid("errors.invalid")); }
            let password_hash = if input.require_login || !input.password.is_empty() { hash(&input.password)? } else { String::new() };
            connection.execute("INSERT INTO roles(name,is_admin) VALUES(?,1)", [input.admin_role.trim()])?;
            let admin_role = connection.last_insert_rowid();
            connection.execute("INSERT INTO roles(name) VALUES(?)", [input.cashier_role.trim()])?;
            let cashier_role = connection.last_insert_rowid();
            for permission in ["pos.sell", "registers.operate", "products.view", "stock.view"] {
                connection.execute("INSERT INTO role_permissions(role_id,permission) VALUES(?,?)", params![cashier_role, permission])?;
            }
            for (position, name) in input.price_levels.iter().enumerate() {
                common::text(name, 100)?;
                connection.execute("INSERT INTO price_levels(name,position,is_default) VALUES(?,?,?)", params![name.trim(), position as i64, position == 0])?;
            }
            connection.execute("INSERT INTO registers(name,is_default) VALUES(?,1)", [input.register_name.trim()])?;
            connection.execute("INSERT INTO users(username,display_name,password_hash,role_id,language) VALUES(?,?,?,?,?)", params![input.username.trim(), input.display_name.trim(), password_hash, admin_role, input.language])?;
            let id = connection.last_insert_rowid();
            if !input.require_login {
                connection.execute("UPDATE settings SET value='0' WHERE key='auth.required'", [])?;
                connection.execute("UPDATE settings SET value=? WHERE key='auth.ownerId'", [id.to_string()])?;
            }
            Ok(json!({ "id": id }))
        }
        "set_login_required" => {
            #[derive(Deserialize)] struct Input { required: bool, password: Option<String> }
            let input: Input = common::decode(payload)?;
            let id = permissions::user(session)?.user_id;
            if input.required {
                if let Some(password) = &input.password { connection.execute("UPDATE users SET password_hash=? WHERE id=?", params![hash(password)?, id])?; }
                // Everyone must be able to sign in once sign-in is required: at least this account needs a password.
                let encoded: String = connection.query_row("SELECT password_hash FROM users WHERE id=?", [id], |row| row.get(0))?;
                if encoded.is_empty() { return Err(AppError::invalid("errors.passwordRequired")); }
                connection.execute("UPDATE settings SET value='1' WHERE key='auth.required'", [])?;
            } else {
                connection.execute("UPDATE settings SET value='0' WHERE key='auth.required'", [])?;
                connection.execute("UPDATE settings SET value=? WHERE key='auth.ownerId'", [id.to_string()])?;
            }
            Ok(Value::Null)
        }
        "login" => {
            let input: Login = common::decode(payload)?;
            common::text(&input.username, 100)?;
            let credentials: Option<(i64, String)> = connection.query_row("SELECT id,password_hash FROM users WHERE username=? AND active=1", [input.username.trim()], |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
            let Some((id, encoded)) = credentials else {
                let _ = hash("timing-only-not-an-account-password");
                return Err(AppError::new("unauthenticated", "errors.invalidCredentials"));
            };
            verify(&input.password, &encoded)?;
            *next_session = Some(id);
            common::encode(load_session(connection, Some(id))?)
        }
        "session" => common::encode(session),
        "logout" => { *next_session = None; Ok(Value::Null) }
        "change_own_password" => {
            #[derive(Deserialize)] struct Password { current: String, next: String }
            let input: Password = common::decode(payload)?;
            let id = permissions::user(session)?.user_id;
            let encoded: String = connection.query_row("SELECT password_hash FROM users WHERE id=?", [id], |row| row.get(0))?;
            if !encoded.is_empty() { verify(&input.current, &encoded)?; }
            connection.execute("UPDATE users SET password_hash=? WHERE id=?", params![hash(&input.next)?, id])?;
            Ok(Value::Null)
        }
        "set_own_language" => {
            #[derive(Deserialize)] struct Language { language: String }
            let input: Language = common::decode(payload)?;
            common::language(&input.language)?;
            connection.execute("UPDATE users SET language=? WHERE id=?", params![input.language, permissions::user(session)?.user_id])?;
            Ok(Value::Null)
        }
        "list_users" => {
            let mut users = common::rows(connection, "SELECT id,username,display_name AS displayName,role_id AS roleId,active,language FROM users ORDER BY username", [])?;
            for user in &mut users { user["active"] = Value::Bool(user["active"] == 1); }
            Ok(json!(users))
        }
        "save_user" => {
            let input: UserInput = common::decode(payload)?;
            common::text(&input.username, 100)?;
            common::text(&input.display_name, 200)?;
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE users SET username=?,display_name=?,role_id=?,active=? WHERE id=?", params![input.username.trim(), input.display_name.trim(), input.role_id, input.active, id])?)?;
                if let Some(password) = input.password { connection.execute("UPDATE users SET password_hash=? WHERE id=?", params![hash(&password)?, id])?; }
                id
            } else {
                let password = input.password.ok_or_else(|| AppError::invalid("errors.passwordRequired"))?;
                connection.execute("INSERT INTO users(username,display_name,role_id,active,password_hash) VALUES(?,?,?,?,?)", params![input.username.trim(), input.display_name.trim(), input.role_id, input.active, hash(&password)?])?;
                connection.last_insert_rowid()
            };
            protect_admin(connection)?;
            Ok(json!({ "id": id }))
        }
        "list_roles" => {
            let mut roles = common::rows(connection, "SELECT id,name,is_admin AS isAdmin FROM roles ORDER BY name", [])?;
            for role in &mut roles {
                let id = role["id"].as_i64().ok_or_else(AppError::internal)?;
                let admin = role["isAdmin"] == 1;
                role["isAdmin"] = json!(admin);
                let mut statement = connection.prepare("SELECT permission FROM role_permissions WHERE role_id=? ORDER BY permission")?;
                let assigned = statement.query_map([id], |row| row.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
                role["permissions"] = if admin { json!(permissions::ALL) } else { json!(assigned) };
            }
            Ok(json!(roles))
        }
        "save_role" => {
            let input: RoleInput = common::decode(payload)?;
            common::text(&input.name, 100)?;
            let mut unique = HashSet::new();
            for permission in &input.permissions {
                if !permissions::ALL.contains(&permission.as_str()) || !unique.insert(permission) { return Err(AppError::invalid("errors.invalidPermission")); }
            }
            let id = if let Some(id) = input.id {
                common::changed(connection.execute("UPDATE roles SET name=? WHERE id=?", params![input.name.trim(), id])?)?;
                id
            } else {
                connection.execute("INSERT INTO roles(name) VALUES(?)", [input.name.trim()])?;
                connection.last_insert_rowid()
            };
            connection.execute("DELETE FROM role_permissions WHERE role_id=?", [id])?;
            for permission in input.permissions { connection.execute("INSERT INTO role_permissions(role_id,permission) VALUES(?,?)", params![id, permission])?; }
            protect_admin(connection)?;
            Ok(json!({ "id": id }))
        }
        "delete_role" => {
            let id = common::id(payload)?;
            let admin: bool = connection.query_row("SELECT is_admin FROM roles WHERE id=?", [id], |row| row.get(0))?;
            if admin { return Err(AppError::conflict("errors.adminRole")); }
            common::changed(connection.execute("DELETE FROM roles WHERE id=?", [id])?)?;
            Ok(Value::Null)
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}