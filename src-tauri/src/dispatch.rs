use crate::{commands, error::{AppError, Result}, models::Session};
use rusqlite::Connection;
use serde_json::Value;

pub fn dispatch(connection: &Connection, command: &str, payload: &Value, session: Option<&Session>, next_session: &mut Option<i64>) -> Result<Value> {
    match command {
        "setup_status" | "list_login_users" | "create_first_admin" | "login" | "session" | "logout" | "change_own_password" | "set_own_language"
        | "set_login_required" | "list_users" | "save_user" | "list_roles" | "save_role" | "delete_role" => commands::users::handle(connection, command, payload, session, next_session),
        "get_settings" | "save_settings" => commands::settings::handle(connection, command, payload),
        "list_categories" | "save_category" | "delete_category" | "list_price_levels" | "save_price_level" | "delete_price_level"
        | "search_products" | "lookup_barcode" | "get_product" | "save_product" | "delete_product"
        | "list_brands" | "save_brand" | "delete_brand" | "list_attributes" | "save_attribute" | "delete_attribute"
        | "generate_variants" | "apply_parent_prices" | "import_catalog" | "set_price" => commands::catalog::handle(connection, command, payload, crate::permissions::user(session)?),
        "list_customers" | "get_customer" | "save_customer" => commands::customers::handle(connection, command, payload),
        "stock_list" | "stock_movements" | "stock_adjust" | "stock_batch" => commands::stock::handle(connection, command, payload, crate::permissions::user(session)?),
        "list_documents" | "get_document" | "save_document" | "delete_draft" | "validate_document" | "cancel_document" | "convert_document" | "add_payment" | "document_print_data" => commands::documents::handle(connection, command, payload, crate::permissions::user(session)?),
        "list_registers" | "save_register" | "delete_register" | "register_open" | "register_current" | "register_ensure" | "cash_move" | "register_close" | "register_sessions" | "register_report" => commands::registers::handle(connection, command, payload, crate::permissions::user(session)?),
        "pos_checkout" | "pos_refund" | "pos_recent_tickets" => commands::pos::handle(connection, command, payload, crate::permissions::user(session)?),
        "customer_balances" | "customer_detail" | "save_debt" | "settle_debt" | "delete_debt" | "notifications" | "dashboard" => commands::insights::handle(connection, command, payload, crate::permissions::user(session)?),
        "list_suppliers" | "get_supplier" | "save_supplier" | "list_purchases" | "get_purchase" | "save_purchase" | "order_purchase" | "receive_purchase" | "cancel_purchase" | "delete_purchase" | "pay_supplier" | "restock_suggestions" => commands::supply::handle(connection, command, payload, crate::permissions::user(session)?),
        "sales_journal" | "daily_summary" => commands::journal::handle(connection, command, payload),
        "activity_log" => commands::activity::list(connection, payload),
        "list_templates" | "save_template" | "delete_template" => commands::templates::handle(connection, command, payload),
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}

pub fn mutates(command: &str) -> bool {
    matches!(command, "create_first_admin" | "login" | "logout" | "change_own_password" | "set_own_language"
        | "save_user" | "save_role" | "delete_role" | "save_settings" | "save_category" | "delete_category"
        | "save_price_level" | "delete_price_level" | "save_product" | "delete_product" | "save_customer"
        | "save_brand" | "delete_brand" | "save_attribute" | "delete_attribute" | "generate_variants" | "apply_parent_prices" | "import_catalog" | "set_login_required" | "set_price"
        | "stock_adjust" | "stock_batch" | "save_document" | "delete_draft" | "validate_document" | "cancel_document"
        | "convert_document" | "add_payment" | "save_register" | "register_open" | "register_ensure" | "cash_move" | "register_close"
        | "pos_checkout" | "pos_refund" | "save_template" | "delete_template" | "delete_register" | "save_debt" | "settle_debt" | "delete_debt"
        | "save_supplier" | "save_purchase" | "order_purchase" | "receive_purchase" | "cancel_purchase" | "delete_purchase" | "pay_supplier")
}