use crate::common;
use crate::error::{AppError, Result};
use crate::models::Session;
use rusqlite::Connection;
use serde_json::Value;

pub const ALL: &[&str] = &[
    "pos.sell", "pos.on_account", "pos.discount", "pos.price_override", "pos.refund", "products.view", "products.edit", "products.delete",
    "prices.edit", "customers.edit", "customers.debts", "dashboard.view", "stock.view", "stock.adjust", "stock.receive", "supply.view", "supply.edit", "supply.pay", "documents.view", "documents.create",
    "documents.validate", "documents.cancel", "journal.view", "journal.activity", "registers.operate", "registers.manage",
    "templates.edit", "users.manage", "settings.edit",
];

pub fn has(session: &Session, permission: &str) -> bool {
    ALL.contains(&permission) && (session.is_admin || session.permissions.iter().any(|entry| entry == permission))
}
pub fn require(session: &Session, permission: &str) -> Result<()> {
    if !has(session, permission) { return Err(AppError::denied(permission)); }
    Ok(())
}
pub fn user(session: Option<&Session>) -> Result<&Session> {
    session.ok_or_else(|| AppError::new("unauthenticated", "errors.unauthenticated"))
}

pub fn authorize(connection: &Connection, command: &str, payload: &Value, session: Option<&Session>) -> Result<()> {
    let need = match command {
        "setup_status" | "list_login_users" | "create_first_admin" | "login" | "session" => return Ok(()),
        "logout" | "change_own_password" | "set_own_language" | "get_settings" | "list_categories" | "list_price_levels"
        | "search_products" | "lookup_barcode" | "list_brands" | "list_attributes" | "list_customers" | "get_customer" | "list_registers" | "register_current" | "list_templates" => "",
        "list_users" | "save_user" | "list_roles" | "save_role" | "delete_role" | "set_login_required" => "users.manage",
        "save_settings" => "settings.edit",
        "save_category" | "delete_category" | "save_product" | "save_brand" | "delete_brand" | "save_attribute" | "delete_attribute" | "generate_variants" | "import_catalog" => "products.edit",
        "apply_parent_prices" => {
            let session = user(session)?;
            require(session, "products.edit")?;
            return require(session, "prices.edit");
        }
        "save_price_level" | "delete_price_level" | "set_price" => "prices.edit",
        "delete_product" => "products.delete",
        "get_product" => {
            let session = user(session)?;
            return if has(session, "products.view") || has(session, "pos.sell") { Ok(()) } else { Err(AppError::denied("products.view")) };
        }
        "save_customer" => "customers.edit",
        "stock_list" | "stock_movements" => "stock.view",
        "stock_adjust" | "stock_batch" => "stock.adjust",
        "list_documents" => "documents.view",
        "get_document" => {
            let session = user(session)?;
            if has(session, "documents.view") { return Ok(()); }
            require(session, "pos.refund")?;
            let kind: String = connection.query_row("SELECT kind FROM documents WHERE id=?", [common::id(payload)?], |row| row.get(0))?;
            return if kind == "ticket" { Ok(()) } else { Err(AppError::denied("documents.view")) };
        }
        "save_document" | "delete_draft" | "validate_document" => {
            let session = user(session)?;
            let kind = if command == "save_document" {
                payload.get("kind").and_then(Value::as_str).ok_or_else(|| AppError::invalid("errors.invalid"))?.to_string()
            } else {
                connection.query_row("SELECT kind FROM documents WHERE id=?", [common::id(payload)?], |row| row.get::<_, String>(0))?
            };
            let permission = if kind == "receipt" { "stock.receive" } else if command == "validate_document" { "documents.validate" } else { "documents.create" };
            return require(session, permission);
        }
        "cancel_document" => "documents.cancel",
        "convert_document" => "documents.create",
        "add_payment" => {
            let session = user(session)?;
            return if has(session, "documents.create") || has(session, "customers.debts") || has(session, "pos.on_account") { Ok(()) } else { Err(AppError::denied("documents.create")) };
        }
        "document_print_data" => {
            let session = user(session)?;
            if has(session, "documents.view") { return Ok(()); }
            require(session, "pos.sell")?;
            let kind: String = connection.query_row("SELECT kind FROM documents WHERE id=?", [common::id(payload)?], |row| row.get(0))?;
            return if kind == "ticket" { Ok(()) } else { Err(AppError::denied("documents.view")) };
        }
        "save_register" | "delete_register" | "register_sessions" => "registers.manage",
        "notifications" => "",
        "dashboard" => "dashboard.view",
        "customer_detail" | "customer_balances" => {
            let session = user(session)?;
            return if has(session, "documents.view") || has(session, "customers.debts") { Ok(()) } else { Err(AppError::denied("documents.view")) };
        }
        "save_debt" | "settle_debt" | "delete_debt" => "customers.debts",
        "register_ensure" => {
            let session = user(session)?;
            return if has(session, "pos.sell") || has(session, "registers.operate") { Ok(()) } else { Err(AppError::denied("pos.sell")) };
        }
        "register_open" | "register_close" | "cash_move" => "registers.operate",
        "register_report" => {
            let session = user(session)?;
            return if has(session, "registers.manage") { Ok(()) } else { require(session, "registers.operate") };
        }
        "list_suppliers" => {
            let session = user(session)?;
            return if has(session, "supply.view") || has(session, "products.edit") { Ok(()) } else { Err(AppError::denied("supply.view")) };
        }
        "get_supplier" | "list_purchases" | "get_purchase" | "restock_suggestions" => "supply.view",
        "save_supplier" | "save_purchase" | "order_purchase" | "cancel_purchase" | "delete_purchase" => "supply.edit",
        "receive_purchase" => "stock.receive",
        "pay_supplier" => "supply.pay",
        "pos_checkout" | "pos_recent_tickets" => "pos.sell",
        "pos_refund" => "pos.refund",
        "sales_journal" | "daily_summary" => "journal.view",
        "activity_log" => "journal.activity",
        "save_template" | "delete_template" => "templates.edit",
        _ => return Err(AppError::denied("errors.unknownCommand")),
    };
    let session = user(session)?;
    if need.is_empty() { Ok(()) } else { require(session, need) }
}