use crate::{common, error::{AppError, Result}, money};
use chrono::Datelike;
use rusqlite::{params, Connection};

pub fn next(connection: &Connection, kind: &str, date: &str) -> Result<String> {
    common::kind(kind)?;
    sequence(connection, kind, date)
}

/// Next number for a sequence whose prefix is stored as `numbering.<kind>`.
pub fn sequence(connection: &Connection, kind: &str, date: &str) -> Result<String> {
    let year = common::date(date)?.year();
    let prefix: String = connection.query_row("SELECT value FROM settings WHERE key=?", [format!("numbering.{kind}")], |row| row.get(0))?;
    common::text(&prefix, 24)?;
    let value: i64 = connection.query_row(
        "INSERT INTO sequences(kind,year,value) VALUES(?1,?2,1) ON CONFLICT(kind,year) DO UPDATE SET value=value+1 RETURNING value",
        params![kind, year], |row| row.get(0),
    )?;
    money::positive(value).map_err(|_| AppError::invalid("errors.overflow"))?;
    Ok(format!("{prefix}{year}-{value:05}"))
}