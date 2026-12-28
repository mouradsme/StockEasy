use crate::{commands, common, db, dispatch, error::{AppError, Result}, permissions};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::{json, Value};
use std::{path::Path, sync::Mutex};

pub struct State {
    inner: Mutex<Inner>,
    /// The `no-login` build: there is no sign-in at all, whatever the database says.
    /// The database is left as it is, so the normal build still asks for passwords afterwards.
    no_login: bool,
    /// The `no-registers` build: no tills, so no till commands and no session on any sale or payment.
    no_registers: bool,
}

const NO_LOGIN: bool = cfg!(feature = "no-login");
const NO_REGISTERS: bool = cfg!(feature = "no-registers");
struct Inner { connection: Connection, session_id: Option<i64> }

impl State {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self { inner: Mutex::new(Inner { connection: db::open(path)?, session_id: None }), no_login: NO_LOGIN, no_registers: NO_REGISTERS })
    }

    pub fn memory() -> Result<Self> {
        let mut connection = Connection::open_in_memory()?;
        db::initialize(&mut connection)?;
        Ok(Self { inner: Mutex::new(Inner { connection, session_id: None }), no_login: NO_LOGIN, no_registers: NO_REGISTERS })
    }

    pub fn execute(&self, command: &str, mut payload: Value) -> Result<Value> {
        common::check_numbers(&payload)?;
        if !payload.is_object() { return Err(AppError::invalid("errors.invalid")); }
        if self.no_login {
            if matches!(command, "login" | "logout" | "list_login_users" | "set_login_required" | "change_own_password") {
                return Err(AppError::new("denied", "errors.signInUnavailable"));
            }
            if command == "create_first_admin" {
                payload["requireLogin"] = json!(false);
                payload["password"] = json!("");
            }
        }
        if self.no_registers && matches!(command, "list_registers" | "save_register" | "delete_register" | "register_open" | "register_current"
            | "register_ensure" | "cash_move" | "register_close" | "register_sessions" | "register_report") {
            return Err(AppError::new("denied", "errors.registersUnavailable"));
        }
        let mut inner = self.inner.lock().map_err(|_| AppError::internal())?;
        let mut next_session = inner.session_id;
        let transaction = inner.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut session = commands::users::load_session(&transaction, next_session)?;
        if session.is_none() {
            // Without sign-in, every request runs as the owner's account (signing out is not offered).
            next_session = if self.no_login { commands::users::owner(&transaction)? }
                else if command == "logout" { None }
                else { commands::users::auto_user(&transaction)? };
            session = commands::users::load_session(&transaction, next_session)?;
        }
        if let Some(session) = &mut session { session.no_registers = self.no_registers; }
        permissions::authorize(&transaction, command, &payload, session.as_ref())?;
        let mut result = dispatch::dispatch(&transaction, command, &payload, session.as_ref(), &mut next_session)?;
        if self.no_login && command == "setup_status" {
            result["loginRequired"] = json!(false);
            result["noLogin"] = json!(true);
        }
        if self.no_registers && command == "setup_status" { result["noRegisters"] = json!(true); }
        common::check_numbers(&result)?;
        if dispatch::mutates(command) {
            let actor = session.as_ref().map(|session| session.user_id).or(next_session).or_else(|| if command == "create_first_admin" { result.get("id").and_then(Value::as_i64) } else { None });
            let entity = result.get("id").or_else(|| result.get("sessionId")).or_else(|| payload.get("id")).or_else(|| payload.get("documentId")).or_else(|| payload.get("sessionId")).or_else(|| payload.get("productId")).and_then(Value::as_i64);
            commands::activity::record(&transaction, actor, command, entity)?;
        }
        next_session = commands::users::load_session(&transaction, next_session)?.map(|session| session.user_id);
        transaction.commit()?;
        inner.session_id = next_session;
        Ok(result)
    }

    /// The normal build's behaviour, whichever features the tests are compiled with.
    #[cfg(test)]
    pub(crate) fn normal_build(mut self) -> Self {
        self.no_login = false;
        self.no_registers = false;
        self
    }

    /// Reopens the same database as the no-registers build would.
    #[cfg(test)]
    pub(crate) fn without_registers(mut self) -> Self {
        self.no_registers = true;
        self
    }

    /// Reopens the same database as the no-login build would.
    #[cfg(test)]
    pub(crate) fn without_login(mut self) -> Self {
        self.no_login = true;
        self.inner.get_mut().unwrap().session_id = None;
        self
    }

    #[cfg(test)]
    pub(crate) fn inspect<T>(&self, inspect: impl FnOnce(&Connection) -> T) -> T {
        inspect(&self.inner.lock().unwrap().connection)
    }
}