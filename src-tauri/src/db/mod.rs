use crate::error::{AppError, Result};
use rusqlite::{Connection, TransactionBehavior};
use std::path::Path;
use std::time::Duration;

pub const LATEST: i64 = 12;

pub fn open(path: &Path) -> Result<Connection> {
    let mut connection = Connection::open(path)?;
    initialize(&mut connection)?;
    Ok(connection)
}

pub fn initialize(connection: &mut Connection) -> Result<()> {
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;")?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > LATEST { return Err(AppError::conflict("errors.databaseVersion")); }
    if version < 1 { transaction.execute_batch(include_str!("migrations/0001_init.sql"))?; }
    if version < 2 { transaction.execute_batch(include_str!("migrations/0002_insights.sql"))?; }
    if version < 3 { transaction.execute_batch(include_str!("migrations/0003_on_account.sql"))?; }
    if version < 4 { transaction.execute_batch(include_str!("migrations/0004_supply.sql"))?; }
    if version < 5 { transaction.execute_batch(include_str!("migrations/0005_barcode_toggle.sql"))?; }
    if version < 6 { transaction.execute_batch(include_str!("migrations/0006_simple_till_printing.sql"))?; }
    if version < 7 { transaction.execute_batch(include_str!("migrations/0007_setup_wizard.sql"))?; }
    if version < 8 { transaction.execute_batch(include_str!("migrations/0008_catalog_variants.sql"))?; }
    if version < 9 { transaction.execute_batch(include_str!("migrations/0009_units_counter_attributes.sql"))?; }
    if version < 10 { transaction.execute_batch(include_str!("migrations/0010_line_measure.sql"))?; }
    if version < 11 { transaction.execute_batch(include_str!("migrations/0011_sell_ignoring_stock.sql"))?; }
    if version < 12 { transaction.execute_batch(include_str!("migrations/0012_cursor.sql"))?; }
    if version < LATEST { transaction.pragma_update(None, "user_version", LATEST)?; }
    transaction.commit()?;
    Ok(())
}