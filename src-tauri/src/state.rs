use crate::{commands, common, db, dispatch, error::{AppError, Result}, permissions};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::Value;
use std::{path::Path, sync::Mutex};

pub struct State { inner: Mutex<Inner> }
struct Inner { connection: Connection, session_id: Option<i64> }

impl State {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self { inner: Mutex::new(Inner { connection: db::open(path)?, session_id: None }) })
    }

    pub fn memory() -> Result<Self> {
        let mut connection = Connection::open_in_memory()?;
        db::initialize(&mut connection)?;
        Ok(Self { inner: Mutex::new(Inner { connection, session_id: None }) })
    }

    pub fn execute(&self, command: &str, payload: Value) -> Result<Value> {
        common::check_numbers(&payload)?;
        if !payload.is_object() { return Err(AppError::invalid("errors.invalid")); }
        let mut inner = self.inner.lock().map_err(|_| AppError::internal())?;
        let mut next_session = inner.session_id;
        let transaction = inner.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut session = commands::users::load_session(&transaction, next_session)?;
        if session.is_none() {
            // Without sign-in, every request runs as the owner's account (signing out is not offered).
            next_session = if command == "logout" { None } else { commands::users::auto_user(&transaction)? };
            session = commands::users::load_session(&transaction, next_session)?;
        }
        permissions::authorize(&transaction, command, &payload, session.as_ref())?;
        let result = dispatch::dispatch(&transaction, command, &payload, session.as_ref(), &mut next_session)?;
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

    #[cfg(test)]
    pub(crate) fn inspect<T>(&self, inspect: impl FnOnce(&Connection) -> T) -> T {
        inspect(&self.inner.lock().unwrap().connection)
    }
}