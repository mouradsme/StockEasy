use crate::{common, error::AppError, money::MAX_SAFE, state::State};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn call(state: &State, command: &str, payload: Value) -> Value {
    state.execute(command, payload).unwrap_or_else(|error| panic!("{command}: {error}"))
}

fn fail(state: &State, command: &str, payload: Value, message: &str) -> AppError {
    let error = state.execute(command, payload).unwrap_err();
    assert_eq!(error.message, message, "{command}: {error:?}");
    error
}

fn setup_payload() -> Value {
    json!({ "username": "admin", "displayName": "Administrator", "password": "test-secret-123", "language": "fr", "adminRole": "Administrators", "cashierRole": "Cashiers", "priceLevels": ["Retail", "Wholesale"], "registerName": "Counter" })
}

fn setup() -> State {
    let state = State::memory().unwrap().normal_build();
    call(&state, "create_first_admin", setup_payload());
    login(&state, "admin");
    // Most tests exercise the manual till; the automatic one has its own test.
    // and follow the stock, which the shop has to ask for.
    call(&state, "save_settings", json!({ "values": { "registers.auto": "0", "stock.allowNegative": "0" } }));
    state
}

fn login(state: &State, username: &str) -> Value {
    call(state, "login", json!({ "username": username, "password": "test-secret-123" }))
}

fn product_input(sku: &str, price: i64, initial: i64) -> Value {
    json!({ "sku": sku, "name": sku, "unit": "U", "taxRate": 1900, "cost": 50, "minStock": 1000, "active": true, "categoryId": null, "barcodes": [format!("BAR-{sku}")], "prices": [{"priceLevelId": 1, "price": price}], "initialStock": initial })
}

fn product(state: &State, sku: &str, price: i64, initial: i64) -> i64 {
    call(state, "save_product", product_input(sku, price, initial))["id"].as_i64().unwrap()
}

fn open(state: &State, register_id: i64, opening_float: i64) -> i64 {
    call(state, "register_open", json!({ "registerId": register_id, "openingFloat": opening_float }))["sessionId"].as_i64().unwrap()
}

fn checkout(session_id: i64, product_id: i64, qty: i64, price: i64, payments: Value) -> Value {
    json!({ "sessionId": session_id, "priceLevelId": 1, "discount": 0, "lines": [{ "productId": product_id, "qty": qty, "unitPrice": price, "discount": 0 }], "payments": payments })
}

fn draft(state: &State, kind: &str, product_id: i64, qty: i64, price: i64, date: &str) -> i64 {
    call(state, "save_document", json!({ "kind": kind, "date": date, "priceLevelId": 1, "discount": 0, "lines": [{ "productId": product_id, "qty": qty, "unitPrice": price, "discount": 0 }] }))["id"].as_i64().unwrap()
}

fn validate(state: &State, id: i64) -> String {
    call(state, "validate_document", json!({ "id": id }))["number"].as_str().unwrap().to_owned()
}

fn scalar(connection: &Connection, sql: &str) -> i64 { connection.query_row(sql, [], |row| row.get(0)).unwrap() }

fn ledger(state: &State) {
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM products p WHERE stock_qty != (SELECT COALESCE(SUM(qty),0) FROM stock_movements WHERE product_id=p.id)"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM documents d WHERE total_ttc != (SELECT COALESCE(SUM(total_ttc),0) FROM document_lines WHERE document_id=d.id) OR total_ht+total_tax!=total_ttc"), 0);
    });
}

fn add_cashier(state: &State, username: &str) -> i64 {
    call(state, "save_user", json!({ "username": username, "displayName": username, "roleId": 2, "active": true, "password": "test-secret-123" }))["id"].as_i64().unwrap()
}

#[test]
fn migration_and_setup_are_atomic_without_default_credentials() {
    let state = State::memory().unwrap();
    assert_eq!(call(&state, "setup_status", json!({})), json!({ "needsAdmin": true, "loginRequired": true }));
    assert!(call(&state, "session", json!({})).is_null());
    fail(&state, "get_settings", json!({}), "errors.unauthenticated");
    fail(&state, "invented_handler", json!({}), "errors.unknownCommand");
    let mut weak = setup_payload(); weak["password"] = json!("short");
    fail(&state, "create_first_admin", weak, "errors.passwordLength");
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM users"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM roles"), 0);
        assert_eq!(scalar(connection, "PRAGMA user_version"), crate::db::LATEST);
        assert_eq!(scalar(connection, "PRAGMA foreign_keys"), 1);
        for table in ["settings", "roles", "role_permissions", "users", "categories", "price_levels", "products", "product_barcodes", "product_prices", "customers", "documents", "document_lines", "payments", "registers", "register_sessions", "cash_movements", "stock_movements", "sequences", "print_templates", "activity_log"] {
            assert_eq!(connection.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?", [table], |row| row.get::<_, i64>(0)).unwrap(), 1);
        }
    });
    call(&state, "create_first_admin", setup_payload());
    fail(&state, "create_first_admin", setup_payload(), "errors.alreadySetup");
    fail(&state, "login", json!({"username":"admin","password":"incorrect"}), "errors.invalidCredentials");
    let session = login(&state, "admin");
    assert_eq!(session["isAdmin"], true);
    assert_eq!(session["userId"], 1);
    assert_eq!(session["permissions"].as_array().unwrap().len(), crate::permissions::ALL.len());
    state.inspect(|connection| {
        let hash: String = connection.query_row("SELECT password_hash FROM users WHERE id=1", [], |row| row.get(0)).unwrap();
        assert!(hash.starts_with("$argon2id$"));
        let details: String = connection.query_row("SELECT group_concat(details) FROM activity_log", [], |row| row.get(0)).unwrap();
        assert!(!details.contains("test-secret"));
    });
}

#[test]
fn permissions_and_active_status_are_reloaded_from_database() {
    let state = setup();
    let product_id = product(&state, "P", 100, 1000);
    let cashier = add_cashier(&state, "cashier");
    login(&state, "cashier");
    fail(&state, "list_users", json!({}), "users.manage");
    fail(&state, "stock_adjust", json!({"productId":product_id,"countedQty":2000,"reason":"count"}), "stock.adjust");
    state.inspect(|connection| { connection.execute("INSERT INTO role_permissions(role_id,permission) VALUES(2,'stock.adjust')", []).unwrap(); });
    call(&state, "stock_adjust", json!({"productId":product_id,"countedQty":2000,"reason":"count"}));
    state.inspect(|connection| { connection.execute("DELETE FROM role_permissions WHERE role_id=2 AND permission='stock.adjust'", []).unwrap(); });
    fail(&state, "stock_adjust", json!({"productId":product_id,"countedQty":1000,"reason":"count"}), "stock.adjust");
    state.inspect(|connection| { connection.execute("UPDATE users SET active=0 WHERE id=?", [cashier]).unwrap(); });
    assert!(call(&state, "session", json!({})).is_null());
    fail(&state, "get_settings", json!({}), "errors.unauthenticated");
    ledger(&state);
}

#[test]
fn last_admin_role_and_password_language_guards() {
    let state = setup();
    fail(&state, "save_user", json!({"id":1,"username":"admin","displayName":"Admin","roleId":2,"active":true}), "errors.lastAdmin");
    fail(&state, "save_user", json!({"id":1,"username":"admin","displayName":"Admin","roleId":1,"active":false}), "errors.lastAdmin");
    fail(&state, "delete_role", json!({"id":1}), "errors.adminRole");
    fail(&state, "save_role", json!({"name":"Bad","permissions":["root.everything"]}), "errors.invalidPermission");
    call(&state, "save_role", json!({"id":1,"name":"Renamed admin","permissions":[]}));
    assert_eq!(call(&state, "session", json!({}))["isAdmin"], true);
    fail(&state, "set_own_language", json!({"language":"de"}), "errors.invalidLanguage");
    call(&state, "set_own_language", json!({"language":"ar"}));
    assert_eq!(call(&state, "session", json!({}))["language"], "ar");
    fail(&state, "change_own_password", json!({"current":"wrong","next":"another-secret"}), "errors.invalidCredentials");
    call(&state, "change_own_password", json!({"current":"test-secret-123","next":"another-secret"}));
    call(&state, "logout", json!({}));
    fail(&state, "login", json!({"username":"admin","password":"test-secret-123"}), "errors.invalidCredentials");
    call(&state, "login", json!({"username":"admin","password":"another-secret"}));
}

#[test]
fn refund_permission_can_read_tickets_but_not_other_documents() {
    let state = setup();
    let product_id = product(&state, "RefundAccess", 100, 3000);
    let session = open(&state, 1, 0);
    let ticket = call(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":100}])));
    let invoice = draft(&state, "invoice", product_id, 1000, 100, "2026-12-08");
    let role = call(&state, "save_role", json!({"name":"Refunds","permissions":["pos.refund"]}))["id"].as_i64().unwrap();
    call(&state, "save_user", json!({"username":"refunds","displayName":"Refunds","roleId":role,"active":true,"password":"test-secret-123"}));
    login(&state, "refunds");
    assert_eq!(call(&state, "get_document", json!({"id":ticket["id"]}))["kind"], "ticket");
    fail(&state, "get_document", json!({"id":invoice}), "documents.view");
    fail(&state, "list_documents", json!({}), "documents.view");
}

#[test]
fn product_contract_price_permissions_and_ledger_cache() {
    let state = setup();
    let product_id = product(&state, "P", 119, 1500);
    let found = call(&state, "get_product", json!({"id":product_id}));
    assert_eq!(found["prices"], json!([{"priceLevelId":1,"price":119}]));
    assert_eq!(found["barcodes"], json!(["BAR-P"]));
    assert_eq!(found["stockQty"], 1500);
    assert!(found["active"].is_boolean());
    assert_eq!(call(&state, "lookup_barcode", json!({"code":"BAR-P"})), found);
    let role = call(&state, "save_role", json!({"name":"Editor","permissions":["products.edit","products.view"]}))["id"].as_i64().unwrap();
    call(&state, "save_user", json!({"username":"editor","displayName":"Editor","roleId":role,"active":true,"password":"test-secret-123"}));
    login(&state, "editor");
    let mut input = product_input("New", 50, 1000);
    fail(&state, "save_product", input.clone(), "prices.edit");
    input["prices"] = json!([]);
    fail(&state, "save_product", input, "stock.adjust");
    let mut edit = product_input("P", 119, 1500);
    edit.as_object_mut().unwrap().remove("initialStock"); edit["id"] = json!(product_id); edit["name"] = json!("Updated");
    call(&state, "save_product", edit);
    login(&state, "admin");
    assert_eq!(call(&state, "stock_adjust", json!({"productId":product_id,"countedQty":1250,"reason":"count"}))["delta"], -250);
    assert_eq!(call(&state, "stock_list", json!({"query":"P","lowOnly":false,"limit":10,"offset":0}))["value"], 63);
    ledger(&state);
}

#[test]
fn checkout_records_net_cash_and_change_and_rejects_noncash_overpayment() {
    let state = setup();
    let product_id = product(&state, "P", 100, 5000);
    let session = open(&state, 1, 1000);
    let ticket = call(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"card","amount":60},{"method":"cash","amount":100}])));
    assert_eq!(ticket["change"], 60);
    let document = call(&state, "get_document", json!({"id":ticket["id"]}));
    assert_eq!(document["paid"], 100);
    assert_eq!(document["totalTtc"], 100);
    assert_eq!(call(&state, "register_report", json!({"sessionId":session}))["expected"], 1040);
    fail(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"card","amount":101}])), "errors.nonCashOverpayment");
    fail(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":99}])), "errors.insufficientPayment");
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM documents"), 1);
        assert_eq!(scalar(connection, "SELECT SUM(amount) FROM payments WHERE method='cash'"), 40);
    });
    ledger(&state);
}

#[test]
fn checkout_late_stock_failure_rolls_back_document_payments_stock_and_sequence() {
    let state = setup();
    let first = product(&state, "First", 100, 1000);
    let second = product(&state, "Second", 100, 0);
    let session = open(&state, 1, 0);
    let mut payload = checkout(session, first, 1000, 100, json!([{"method":"cash","amount":200}]));
    payload["lines"].as_array_mut().unwrap().push(json!({"productId":second,"qty":1000,"unitPrice":100,"discount":0}));
    fail(&state, "pos_checkout", payload, "errors.insufficientStock");
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM documents"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM payments"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM sequences"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM stock_movements WHERE kind='sale'"), 0);
    });
    assert_eq!(call(&state, "get_product", json!({"id":first}))["stockQty"], 1000);
    ledger(&state);
}

#[test]
fn cashier_discounts_price_overrides_and_tax_changes_are_gated() {
    let state = setup();
    let product_id = product(&state, "P", 100, 5000);
    add_cashier(&state, "cashier"); login(&state, "cashier");
    let session = open(&state, 1, 0);
    let mut payload = checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":100}]));
    payload["discount"] = json!(1);
    fail(&state, "pos_checkout", payload.clone(), "pos.discount");
    payload["discount"] = json!(0); payload["lines"][0]["unitPrice"] = json!(99);
    fail(&state, "pos_checkout", payload.clone(), "pos.price_override");
    payload["lines"][0]["unitPrice"] = json!(100); payload["lines"][0]["taxRate"] = json!(0);
    fail(&state, "pos_checkout", payload.clone(), "errors.invalidTax");
    payload["lines"][0].as_object_mut().unwrap().remove("taxRate");
    call(&state, "pos_checkout", payload);
    ledger(&state);
}

#[test]
fn partial_refunds_preserve_header_discount_tax_and_cumulative_limits() {
    let state = setup();
    let product_id = product(&state, "P", 119, 3000);
    let session = open(&state, 1, 1000);
    let mut payload = checkout(session, product_id, 3000, 119, json!([{"method":"cash","amount":300}]));
    payload["discount"] = json!(2500); payload["lines"][0]["discount"] = json!(1000);
    let ticket = call(&state, "pos_checkout", payload);
    let original = call(&state, "get_document", json!({"id":ticket["id"]}));
    assert_eq!(original["totalTtc"], 241);
    let line = original["lines"][0]["id"].clone();
    let mut sum_ttc = 0; let mut sum_ht = 0; let mut sum_tax = 0;
    for expected in [80, 81, 80] {
        let refund = call(&state, "pos_refund", json!({"sessionId":session,"ticketId":ticket["id"],"method":"cash","lines":[{"lineId":line,"qty":1000}]}));
        let credit = call(&state, "get_document", json!({"id":refund["id"]}));
        assert_eq!(credit["totalTtc"], expected);
        assert_eq!(credit["paid"], expected);
        sum_ttc += credit["totalTtc"].as_i64().unwrap(); sum_ht += credit["totalHt"].as_i64().unwrap(); sum_tax += credit["totalTax"].as_i64().unwrap();
    }
    assert_eq!(json!(sum_ttc), original["totalTtc"]); assert_eq!(json!(sum_ht), original["totalHt"]); assert_eq!(json!(sum_tax), original["totalTax"]);
    fail(&state, "pos_refund", json!({"sessionId":session,"ticketId":ticket["id"],"method":"cash","lines":[{"lineId":line,"qty":1}]}), "errors.refundLimit");
    assert_eq!(call(&state, "get_product", json!({"id":product_id}))["stockQty"], 3000);
    assert_eq!(call(&state, "register_report", json!({"sessionId":session}))["expected"], 1000);
    assert_eq!(call(&state, "get_document", json!({"id":ticket["id"]}))["paid"], 0);
    ledger(&state);
}

#[test]
fn refund_failure_rolls_back_credit_and_stock_and_duplicates_are_rejected() {
    let state = setup();
    let product_id = product(&state, "P", 100, 1000);
    let session = open(&state, 1, 0);
    let ticket = call(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"card","amount":100}])));
    let line = call(&state, "get_document", json!({"id":ticket["id"]}))["lines"][0]["id"].clone();
    fail(&state, "pos_refund", json!({"sessionId":session,"ticketId":ticket["id"],"method":"cash","lines":[{"lineId":line,"qty":1000}]}), "errors.insufficientCash");
    fail(&state, "pos_refund", json!({"sessionId":session,"ticketId":ticket["id"],"method":"card","lines":[{"lineId":line,"qty":500},{"lineId":line,"qty":500}]}), "errors.duplicateLine");
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM documents WHERE kind='credit'"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM sequences WHERE kind='credit'"), 0);
        assert_eq!(scalar(connection, "SELECT stock_qty FROM products LIMIT 1"), 0);
    });
    ledger(&state);
}

#[test]
fn conversion_cancel_and_yearly_numbering_do_not_double_stock() {
    let state = setup();
    let product_id = product(&state, "P", 100, 5000);
    let delivery = draft(&state, "delivery", product_id, 1000, 100, "2026-12-08");
    assert!(call(&state, "get_document", json!({"id":delivery}))["number"].is_null());
    assert_eq!(validate(&state, delivery), "BL2026-00001");
    let invoice = call(&state, "convert_document", json!({"id":delivery,"to":"invoice"}))["id"].as_i64().unwrap();
    validate(&state, invoice);
    assert_eq!(call(&state, "get_product", json!({"id":product_id}))["stockQty"], 4000);
    fail(&state, "convert_document", json!({"id":delivery,"to":"invoice"}), "errors.constraint");
    fail(&state, "cancel_document", json!({"id":delivery,"reason":"void"}), "errors.documentHasDependents");
    call(&state, "cancel_document", json!({"id":invoice,"reason":"void"}));
    call(&state, "cancel_document", json!({"id":delivery,"reason":"void"}));
    fail(&state, "cancel_document", json!({"id":delivery,"reason":"again"}), "errors.documentImmutable");
    assert_eq!(call(&state, "get_product", json!({"id":product_id}))["stockQty"], 5000);
    let same_year = draft(&state, "delivery", product_id, 1000, 100, "2026-12-09");
    assert_eq!(validate(&state, same_year), "BL2026-00002");
    let next_year = draft(&state, "delivery", product_id, 1000, 100, "2027-01-01");
    assert_eq!(validate(&state, next_year), "BL2027-00001");
    fail(&state, "delete_draft", json!({"id":same_year}), "errors.documentImmutable");
    ledger(&state);
}

#[test]
fn invoice_conversion_shares_payments_and_credit_limits_with_original_ticket() {
    let state = setup();
    let product_id = product(&state, "P", 100, 2000);
    let session = open(&state, 1, 0);
    let ticket = call(&state, "pos_checkout", checkout(session, product_id, 2000, 100, json!([{"method":"cash","amount":200}])));
    let original = call(&state, "get_document", json!({"id":ticket["id"]}));
    let invoice = call(&state, "convert_document", json!({"id":ticket["id"],"to":"invoice"}))["id"].as_i64().unwrap();
    validate(&state, invoice);
    assert_eq!(call(&state, "get_document", json!({"id":invoice}))["paid"], 200);
    fail(&state, "add_payment", json!({"documentId":invoice,"method":"card","amount":1}), "errors.paymentLimit");
    call(&state, "pos_refund", json!({"sessionId":session,"ticketId":ticket["id"],"method":"cash","lines":[{"lineId":original["lines"][0]["id"],"qty":1000}]}));
    let remaining = call(&state, "convert_document", json!({"id":invoice,"to":"credit"}))["id"].as_i64().unwrap();
    assert_eq!(call(&state, "get_document", json!({"id":remaining}))["lines"][0]["qty"], 1000);
    validate(&state, remaining);
    call(&state, "add_payment", json!({"documentId":remaining,"method":"cash","amount":100,"sessionId":session}));
    fail(&state, "convert_document", json!({"id":invoice,"to":"credit"}), "errors.refundLimit");
    assert_eq!(call(&state, "get_product", json!({"id":product_id}))["stockQty"], 2000);
    ledger(&state);
}

#[test]
fn credits_cancel_in_validation_order_not_draft_creation_order() {
    let state = setup();
    let product_id = product(&state, "CreditOrder", 119, 3000);
    let invoice = draft(&state, "invoice", product_id, 3000, 119, "2026-12-08");
    validate(&state, invoice);
    let mut credits = Vec::new();
    for _ in 0..2 {
        let credit = call(&state, "convert_document", json!({"id":invoice,"to":"credit"}))["id"].as_i64().unwrap();
        call(&state, "save_document", json!({"id":credit,"kind":"credit","date":"2026-12-08","priceLevelId":1,"discount":0,"lines":[{"productId":product_id,"qty":1000,"unitPrice":119,"discount":0}]}));
        credits.push(credit);
    }
    validate(&state, credits[1]);
    validate(&state, credits[0]);
    fail(&state, "cancel_document", json!({"id":credits[1],"reason":"earlier validation"}), "errors.laterCreditsExist");
    call(&state, "cancel_document", json!({"id":credits[0],"reason":"latest validation"}));
    call(&state, "cancel_document", json!({"id":credits[1],"reason":"remaining credit"}));
    assert_eq!(call(&state, "get_product", json!({"id":product_id}))["stockQty"], 0);
    ledger(&state);
}

#[test]
fn registers_enforce_ownership_blind_close_and_finality() {
    let state = setup();
    let product_id = product(&state, "P", 100, 2000);
    add_cashier(&state, "alice"); add_cashier(&state, "bob");
    login(&state, "alice");
    let session = open(&state, 1, 100);
    assert_eq!(call(&state, "list_registers", json!({}))[0]["openSession"]["id"], session);
    assert!(call(&state, "register_current", json!({"registerId":1})).get("expected").is_none());
    fail(&state, "register_report", json!({"sessionId":session}), "errors.blindClose");
    call(&state, "cash_move", json!({"sessionId":session,"kind":"in","amount":20,"reason":"float"}));
    call(&state, "cash_move", json!({"sessionId":session,"kind":"out","amount":10,"reason":"safe"}));
    login(&state, "bob");
    fail(&state, "register_close", json!({"sessionId":session,"countedCash":110,"note":""}), "registers.manage");
    fail(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":100}])), "registers.manage");
    login(&state, "alice");
    let close = call(&state, "register_close", json!({"sessionId":session,"countedCash":108,"note":"counted"}));
    assert_eq!(close, json!({"expected":110,"counted":108,"difference":-2}));
    assert_eq!(call(&state, "register_report", json!({"sessionId":session}))["expected"], 110);
    fail(&state, "register_close", json!({"sessionId":session,"countedCash":110,"note":""}), "errors.registerClosed");
    fail(&state, "cash_move", json!({"sessionId":session,"kind":"in","amount":1,"reason":"late"}), "errors.registerClosed");
    fail(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":100}])), "errors.registerClosed");
    assert_ne!(open(&state, 1, 108), session);
    ledger(&state);
}

#[test]
fn receipts_use_receive_permission_and_update_cost() {
    let state = setup();
    let product_id = product(&state, "P", 100, 0);
    let role = call(&state, "save_role", json!({"name":"Receiver","permissions":["stock.receive","products.view"]}))["id"].as_i64().unwrap();
    call(&state, "save_user", json!({"username":"receiver","displayName":"Receiver","roleId":role,"active":true,"password":"test-secret-123"}));
    login(&state, "receiver");
    let receipt = draft(&state, "receipt", product_id, 2500, 75, "2026-12-08");
    assert_eq!(validate(&state, receipt), "BR2026-00001");
    let product = call(&state, "get_product", json!({"id":product_id}));
    assert_eq!(product["stockQty"], 2500); assert_eq!(product["cost"], 75);
    fail(&state, "save_document", json!({"kind":"invoice","date":"2026-12-08","priceLevelId":1,"discount":0,"lines":[{"productId":product_id,"qty":1000,"unitPrice":100,"discount":0}]}), "documents.create");
    ledger(&state);
}

#[test]
fn document_tax_is_authoritative_and_failed_edits_preserve_drafts() {
    let state = setup();
    let product_id = product(&state, "Tax", 119, 1000);
    let id = draft(&state, "invoice", product_id, 1000, 119, "2026-12-08");
    let original = call(&state, "get_document", json!({"id":id}));
    fail(&state, "save_document", json!({"id":id,"kind":"invoice","date":"2026-12-08","priceLevelId":1,"discount":0,"lines":[{"productId":product_id,"qty":1000,"unitPrice":119,"discount":0,"taxRate":0}]}), "errors.invalidTax");
    assert_eq!(call(&state, "get_document", json!({"id":id})), original);
    assert_eq!(original["totalHt"], 100);
    assert_eq!(original["totalTax"], 19);
    ledger(&state);
}

#[test]
fn javascript_unsafe_integer_input_and_aggregate_overflow_are_rejected() {
    let state = setup();
    let mut input = product_input("Unsafe", 100, 0); input["cost"] = json!(MAX_SAFE + 1);
    fail(&state, "save_product", input, "errors.overflow");
    let product_id = product(&state, "P", MAX_SAFE, 2000);
    let session = open(&state, 1, 0);
    fail(&state, "pos_checkout", checkout(session, product_id, 2000, MAX_SAFE, json!([{"method":"cash","amount":MAX_SAFE}])), "errors.overflow");
    state.inspect(|connection| { assert_eq!(scalar(connection, "SELECT COUNT(*) FROM documents"), 0); });
    let float_input = json!({"productId":product_id,"countedQty":1.5,"reason":"fraction"});
    fail(&state, "stock_adjust", float_input, "errors.invalid");
    ledger(&state);
}

#[test]
fn payment_caps_closed_session_and_paid_cancellation_are_enforced() {
    let state = setup();
    let product_id = product(&state, "P", 100, 1000);
    let invoice = draft(&state, "invoice", product_id, 1000, 100, "2026-12-08"); validate(&state, invoice);
    let session = open(&state, 1, 0);
    call(&state, "add_payment", json!({"documentId":invoice,"method":"cash","amount":60,"sessionId":session}));
    fail(&state, "add_payment", json!({"documentId":invoice,"method":"card","amount":41}), "errors.paymentLimit");
    call(&state, "add_payment", json!({"documentId":invoice,"method":"card","amount":40}));
    fail(&state, "cancel_document", json!({"id":invoice,"reason":"void"}), "errors.documentHasPayments");
    call(&state, "register_close", json!({"sessionId":session,"countedCash":60,"note":""}));
    fail(&state, "add_payment", json!({"documentId":invoice,"method":"cash","amount":1,"sessionId":session}), "errors.registerClosed");
    ledger(&state);
}

#[test]
fn journal_search_finds_sales_by_customer_article_number_and_amount() {
    let state = setup();
    let product_id = product(&state, "Béton armé", 12345, 5000);
    let customer = call(&state, "save_customer", json!({"name":"Karim Haddad","phone":"0550 12 34 56","email":"","address":"Oran","nif":"","nis":"","rc":"","ai":"","priceLevelId":null,"active":true,"id":null}))["id"].clone();
    let session = open(&state, 1, 0);
    let mut payload = checkout(session, product_id, 1000, 12345, json!([{"method":"cash","amount":12345}]));
    payload["customerId"] = customer;
    let ticket = call(&state, "pos_checkout", payload);
    call(&state, "pos_checkout", checkout(session, product_id, 1000, 12345, json!([{"method":"cash","amount":12345}])));
    let found = |search: &str| call(&state, "sales_journal", json!({"from":"2000-01-01","to":"2000-01-01","kinds":null,"userId":null,"search":search}))["rows"].as_array().unwrap().len();
    assert_eq!(found(""), 0);
    for search in ["karim", "haddad oran", "0550", "beton karim", ticket["number"].as_str().unwrap()] { assert!(found(search) >= 1, "{search}"); }
    assert_eq!(found("karim beton"), 1);
    assert_eq!(found("123,45"), 2);
    assert_eq!(found("karim nothing"), 0);
}

#[test]
fn journals_count_original_sale_once_even_after_conversion() {
    let state = setup();
    let product_id = product(&state, "P", 100, 1000);
    let session = open(&state, 1, 0);
    let ticket = call(&state, "pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":100}])));
    let invoice = call(&state, "convert_document", json!({"id":ticket["id"],"to":"invoice"}))["id"].as_i64().unwrap(); validate(&state, invoice);
    let summary = call(&state, "daily_summary", json!({"date":common::today()}));
    assert_eq!(summary["count"], 1); assert_eq!(summary["totalTtc"], 100);
    assert_eq!(summary["payments"], json!([{"method":"cash","amount":100}]));
    let printed = call(&state, "document_print_data", json!({"id":invoice}));
    assert!(printed["company"].is_object()); assert_eq!(printed["document"]["id"], invoice);
    ledger(&state);
}

#[test]
fn settings_templates_categories_customers_and_defaults_are_persisted() {
    let state = setup();
    call(&state, "save_settings", json!({"values":{"company.name":"Shop","numbering.invoice":"INV"}}));
    assert_eq!(call(&state, "get_settings", json!({}))["company.name"], "Shop");
    fail(&state, "save_settings", json!({"values":{"numbering.invoice":"TK"}}), "errors.duplicatePrefix");
    fail(&state, "delete_price_level", json!({"id":1}), "errors.defaultPriceLevel");
    call(&state, "save_price_level", json!({"id":2,"name":"Wholesale","position":0,"isDefault":true}));
    let category = call(&state, "save_category", json!({"name":"Food"}))["id"].clone();
    call(&state, "delete_category", json!({"id":category}));
    let customer = call(&state, "save_customer", json!({"name":"Customer","phone":"123","priceLevelId":2}));
    assert_eq!(call(&state, "list_customers", json!({"query":"123","limit":10,"offset":0}))["rows"][0]["id"], customer["id"]);
    let template = call(&state, "save_template", json!({"kind":"ticket","name":"Receipt","language":"fr","body":{"paper":"80mm","blocks":[]},"isDefault":true}));
    let second = call(&state, "save_template", json!({"kind":"ticket","name":"Second","language":"en","body":{"paper":"80mm","blocks":[]},"isDefault":false}));
    call(&state, "delete_template", json!({"id":template["id"]}));
    let templates = call(&state, "list_templates", json!({"kind":"ticket"}));
    assert_eq!(templates[0]["id"], second["id"]); assert_eq!(templates[0]["isDefault"], true); assert!(templates[0]["body"].is_object());
}

#[test]
fn concurrent_checkouts_cannot_oversell() {
    let state = std::sync::Arc::new(setup());
    let product_id = product(&state, "P", 100, 1000);
    let session = open(&state, 1, 0);
    let mut handles = Vec::new();
    for _ in 0..2 {
        let state = state.clone();
        handles.push(std::thread::spawn(move || state.execute("pos_checkout", checkout(session, product_id, 1000, 100, json!([{"method":"cash","amount":100}])))));
    }
    let results: Vec<_> = handles.into_iter().map(|handle| handle.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(results.iter().filter(|result| result.as_ref().is_err_and(|error| error.message == "errors.insufficientStock")).count(), 1);
    ledger(&state);
}

#[test]
fn safe_output_failure_rolls_back_transaction() {
    let state = setup();
    state.inspect(|connection| {
        connection.execute("INSERT INTO categories(id,name) VALUES(?,?)", params![MAX_SAFE, "Boundary"]).unwrap();
    });
    fail(&state, "save_category", json!({"name":"Overflow"}), "errors.overflow");
    state.inspect(|connection| { assert_eq!(scalar(connection, "SELECT COUNT(*) FROM categories WHERE name='Overflow'"), 0); });
}

#[test]
fn migration_is_idempotent_and_newer_databases_are_rejected() {
    let mut connection = Connection::open_in_memory().unwrap();
    crate::db::initialize(&mut connection).unwrap();
    connection.execute("UPDATE settings SET value='Persistent shop' WHERE key='company.name'", []).unwrap();
    crate::db::initialize(&mut connection).unwrap();
    assert_eq!(scalar(&connection, "PRAGMA user_version"), crate::db::LATEST);
    let company: String = connection.query_row("SELECT value FROM settings WHERE key='company.name'", [], |row| row.get(0)).unwrap();
    assert_eq!(company, "Persistent shop");
    connection.pragma_update(None, "user_version", crate::db::LATEST + 1).unwrap();
    assert_eq!(crate::db::initialize(&mut connection).unwrap_err().message, "errors.databaseVersion");
    assert_eq!(scalar(&connection, "PRAGMA user_version"), crate::db::LATEST + 1);
}

#[test]
fn recursive_json_number_checks_reject_fractional_and_unsafe_values() {
    for value in [json!({"nested":[1.5]}), json!(-0.5)] {
        assert_eq!(common::check_numbers(&value).unwrap_err().message, "errors.invalid");
    }
    for value in [json!(MAX_SAFE + 1), json!(-MAX_SAFE - 1), json!(u64::MAX)] {
        assert_eq!(common::check_numbers(&value).unwrap_err().message, "errors.overflow");
    }
    common::check_numbers(&json!({"values":[MAX_SAFE,-MAX_SAFE,0,1000]})).unwrap();
    let state = setup();
    fail(&state, "save_template", json!({"kind":"ticket","name":"Fractional","language":"fr","body":{"blocks":[],"margin":1.5},"isDefault":true}), "errors.invalid");
    assert_eq!(call(&state, "list_templates", json!({})), json!([]));
    ledger(&state);
}
#[test]
fn version_one_databases_migrate_with_a_default_register() {
    let mut connection = Connection::open_in_memory().unwrap();
    connection.execute_batch(include_str!("db/migrations/0001_init.sql")).unwrap();
    connection.execute_batch("INSERT INTO registers(name) VALUES('B'),('A'); PRAGMA user_version=1;").unwrap();
    crate::db::initialize(&mut connection).unwrap();
    assert_eq!(scalar(&connection, "SELECT id FROM registers WHERE is_default=1"), 1);
    assert_eq!(scalar(&connection, "SELECT COUNT(*) FROM settings WHERE key IN ('stock.lowThreshold','customers.reminderDays','pos.autoPrint')"), 3);
}

#[test]
fn default_register_cannot_be_deleted_or_disabled_and_can_move() {
    let state = setup();
    let registers = call(&state, "list_registers", json!({}));
    assert_eq!(registers[0]["isDefault"], true);
    let session = open(&state, 1, 0);
    call(&state, "register_close", json!({"sessionId":session,"countedCash":0,"note":""}));
    fail(&state, "delete_register", json!({"id":1}), "errors.defaultRegister");
    fail(&state, "save_register", json!({"id":1,"name":"Main","active":false}), "errors.defaultRegister");
    let second = call(&state, "save_register", json!({"name":"Second","active":true}))["id"].as_i64().unwrap();
    call(&state, "save_register", json!({"id":second,"name":"Second","active":true,"isDefault":true}));
    let registers = call(&state, "list_registers", json!({}));
    assert_eq!(registers[0]["id"], second);
    assert_eq!(registers.as_array().unwrap().iter().filter(|row| row["isDefault"] == true).count(), 1);
    call(&state, "save_register", json!({"id":1,"name":"Main","active":false}));
    let third = call(&state, "save_register", json!({"name":"Third","active":true}))["id"].clone();
    call(&state, "delete_register", json!({"id":third}));
    fail(&state, "delete_register", json!({"id":1}), "errors.registerInUse");
}

#[test]
fn customer_balances_debts_reminders_and_low_stock() {
    let state = setup();
    let product_id = product(&state, "P", 1000, 10000);
    let low = product(&state, "LOW", 100, 500);
    call(&state, "save_settings", json!({"values":{"customers.reminderDays":"10","stock.lowThreshold":"20000"}}));
    let customer = call(&state, "save_customer", json!({"name":"Owed","phone":"","priceLevelId":null}))["id"].as_i64().unwrap();
    let old = (chrono::Local::now() - chrono::Duration::days(15)).format("%Y-%m-%d").to_string();
    let invoice = call(&state, "save_document", json!({"kind":"invoice","date":old,"customerId":customer,"priceLevelId":1,"discount":0,"lines":[{"productId":product_id,"qty":2000,"unitPrice":1000,"discount":0}]}))["id"].as_i64().unwrap();
    validate(&state, invoice);
    let total = call(&state, "get_document", json!({"id":invoice}))["totalTtc"].as_i64().unwrap();
    call(&state, "add_payment", json!({"documentId":invoice,"method":"cash","amount":500}));
    let debt = call(&state, "save_debt", json!({"customerId":customer,"direction":"weOwe","amount":300,"reason":"deposit","date":common::today()}))["id"].as_i64().unwrap();
    let detail = call(&state, "customer_detail", json!({"id":customer}));
    assert_eq!(detail["balance"]["theyOwe"], total - 500);
    assert_eq!(detail["balance"]["weOwe"], 300);
    assert_eq!(detail["stats"]["count"], 1);
    assert_eq!(detail["topProducts"][0]["qty"], 2000);
    fail(&state, "settle_debt", json!({"debtId":debt,"amount":301,"method":"cash"}), "errors.debtOverpaid");
    call(&state, "settle_debt", json!({"debtId":debt,"amount":100,"method":"cash"}));
    fail(&state, "delete_debt", json!({"id":debt}), "errors.debtSettled");
    fail(&state, "save_debt", json!({"id":debt,"customerId":customer,"direction":"weOwe","amount":50,"date":common::today()}), "errors.debtSettled");
    let notes = call(&state, "notifications", json!({}));
    assert_eq!(notes["debtCount"], 1);
    assert_eq!(notes["debts"][0]["id"], invoice);
    assert_eq!(notes["debts"][0]["days"], 15);
    let lows: Vec<i64> = notes["stock"].as_array().unwrap().iter().map(|row| row["id"].as_i64().unwrap()).collect();
    assert!(lows.contains(&low) && !lows.contains(&product_id));
    assert_eq!(call(&state, "stock_list", json!({"lowOnly":true}))["total"], 1);
    let balances = call(&state, "customer_balances", json!({}));
    assert_eq!(balances["rows"][0]["weOwe"], 200);
    assert_eq!(balances["rows"][0]["overdue"], 1);
    let dashboard = call(&state, "dashboard", json!({"from":old,"to":common::today()}));
    assert_eq!(dashboard["sales"]["net"], total);
    assert_eq!(dashboard["receivables"]["theyOwe"], total - 500);
    assert_eq!(dashboard["topProducts"][0]["productId"], product_id);
    add_cashier(&state, "cashier"); login(&state, "cashier");
    fail(&state, "dashboard", json!({"from":old,"to":common::today()}), "dashboard.view");
    let notes = call(&state, "notifications", json!({}));
    assert_eq!(notes["debtCount"], 0);
    assert_eq!(notes["stockCount"], 1);
    ledger(&state);
}

#[test]
fn on_account_checkout_leaves_a_balance_paid_in_installments() {
    let state = setup();
    let product_id = product(&state, "P", 1000, 10000);
    let customer = call(&state, "save_customer", json!({"name":"Term","phone":"","priceLevelId":null}))["id"].as_i64().unwrap();
    let session = open(&state, 1, 0);
    let mut sale = checkout(session, product_id, 2000, 1000, json!([{"method":"cash","amount":500}]));
    sale["onAccount"] = json!(true);
    fail(&state, "pos_checkout", sale.clone(), "errors.onAccountCustomer");
    sale["customerId"] = json!(customer);
    sale["dueDate"] = json!("2000-01-01");
    fail(&state, "pos_checkout", sale.clone(), "errors.invalidDate");
    let tomorrow = (chrono::Local::now() + chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    sale["dueDate"] = json!(tomorrow);
    let mut plain = sale.clone(); plain["onAccount"] = json!(false); plain["dueDate"] = Value::Null;
    fail(&state, "pos_checkout", plain, "errors.insufficientPayment");
    let ticket = call(&state, "pos_checkout", sale)["id"].as_i64().unwrap();
    let total = call(&state, "get_document", json!({"id":ticket}))["totalTtc"].as_i64().unwrap();
    let detail = call(&state, "customer_detail", json!({"id":customer}));
    assert_eq!(detail["balance"]["theyOwe"], total - 500);
    assert_eq!(detail["openItems"][0]["dueDate"], tomorrow);
    assert_eq!(detail["openItems"][0]["overdue"], false);
    call(&state, "add_payment", json!({"documentId":ticket,"method":"cash","amount":700,"sessionId":session}));
    call(&state, "add_payment", json!({"documentId":ticket,"method":"transfer","amount":total - 1200}));
    fail(&state, "add_payment", json!({"documentId":ticket,"method":"cash","amount":1}), "errors.paymentLimit");
    assert_eq!(call(&state, "customer_detail", json!({"id":customer}))["openItems"], json!([]));
    add_cashier(&state, "cashier"); login(&state, "cashier");
    let mut denied = checkout(session, product_id, 1000, 1000, json!([]));
    denied["onAccount"] = json!(true); denied["customerId"] = json!(customer);
    fail(&state, "pos_checkout", denied, "pos.on_account");
    ledger(&state);
}

#[test]
fn purchases_receive_stock_update_cost_and_track_supplier_balance() {
    let state = setup();
    let a = product(&state, "A", 1000, 0);
    let b = product(&state, "B", 2000, 5000);
    let supplier = call(&state, "save_supplier", json!({"name":"Grossiste","phone":"0555"}))["id"].as_i64().unwrap();
    let suggestion = |state: &State| call(state, "restock_suggestions", json!({})).as_array().unwrap().iter().find(|row| row["productId"] == a).cloned().unwrap();
    assert_eq!(suggestion(&state)["suggested"], 2000);
    assert!(suggestion(&state)["supplierId"].is_null());
    fail(&state, "save_purchase", json!({"supplierId":supplier,"date":"2026-01-10","lines":[]}), "errors.emptyDocument");
    fail(&state, "save_purchase", json!({"supplierId":supplier,"date":"2026-01-10","lines":[{"productId":a,"qty":1000,"unitCost":1},{"productId":a,"qty":1000,"unitCost":1}]}), "errors.duplicateLine");
    let lines = json!([{"productId":a,"qty":2000,"unitCost":80},{"productId":b,"qty":1500,"unitCost":120}]);
    let purchase = call(&state, "save_purchase", json!({"supplierId":supplier,"date":"2026-01-10","lines":lines}))["id"].as_i64().unwrap();
    assert_eq!(call(&state, "get_purchase", json!({"id":purchase}))["total"], 340);
    assert_eq!(suggestion(&state)["onOrder"], 2000);
    assert_eq!(suggestion(&state)["suggested"], 0);
    let number = call(&state, "order_purchase", json!({"id":purchase}))["number"].as_str().unwrap().to_owned();
    assert!(number.starts_with("BA"), "{number}");
    let session = open(&state, 1, 10000);
    fail(&state, "receive_purchase", json!({"id":purchase,"payment":{"amount":341,"method":"cash","sessionId":session}}), "errors.overpayment");
    assert_eq!(call(&state, "get_product", json!({"id":a}))["stockQty"], 0);
    let received = call(&state, "receive_purchase", json!({"id":purchase,"payment":{"amount":100,"method":"cash","sessionId":session}}));
    assert_eq!(received["products"], 2);
    assert_eq!(received["number"], number.as_str());
    let product_a = call(&state, "get_product", json!({"id":a}));
    assert_eq!(product_a["stockQty"], 2000);
    assert_eq!(product_a["cost"], 80);
    assert_eq!(product_a["supplierId"], supplier);
    assert_eq!(call(&state, "get_supplier", json!({"id":supplier}))["owed"], 240);
    state.inspect(|connection| assert_eq!(scalar(connection, "SELECT amount FROM cash_movements WHERE kind='out'"), 100));
    fail(&state, "save_purchase", json!({"id":purchase,"supplierId":supplier,"date":"2026-01-10","lines":lines}), "errors.documentImmutable");
    fail(&state, "cancel_purchase", json!({"id":purchase}), "errors.purchaseHasPayments");
    let second = call(&state, "save_purchase", json!({"supplierId":supplier,"date":"2026-01-11","lines":[{"productId":a,"qty":1000,"unitCost":100}]}))["id"].as_i64().unwrap();
    call(&state, "receive_purchase", json!({"id":second}));
    assert_eq!(call(&state, "get_supplier", json!({"id":supplier}))["owed"], 340);
    fail(&state, "pay_supplier", json!({"supplierId":supplier,"amount":341,"method":"transfer"}), "errors.overpayment");
    call(&state, "pay_supplier", json!({"supplierId":supplier,"amount":300,"method":"transfer"}));
    assert_eq!(call(&state, "get_purchase", json!({"id":purchase}))["paid"], 340);
    assert_eq!(call(&state, "get_purchase", json!({"id":second}))["paid"], 60);
    let third = call(&state, "save_purchase", json!({"supplierId":supplier,"date":"2026-01-12","lines":[{"productId":b,"qty":1000,"unitCost":0}]}))["id"].as_i64().unwrap();
    call(&state, "receive_purchase", json!({"id":third}));
    assert_eq!(call(&state, "get_product", json!({"id":b}))["cost"], 120);
    call(&state, "cancel_purchase", json!({"id":third}));
    assert_eq!(call(&state, "get_product", json!({"id":b}))["stockQty"], 6500);
    let draft_id = call(&state, "save_purchase", json!({"supplierId":supplier,"date":"2026-01-13","lines":[{"productId":b,"qty":1000,"unitCost":5}]}))["id"].as_i64().unwrap();
    call(&state, "delete_purchase", json!({"id":draft_id}));
    let list = call(&state, "list_purchases", json!({"status":"unpaid"}));
    assert_eq!(list["total"], 1);
    assert_eq!(list["owed"], 40);
    ledger(&state);
    add_cashier(&state, "cashier"); login(&state, "cashier");
    fail(&state, "save_supplier", json!({"name":"X"}), "supply.edit");
}

#[test]
fn blank_references_are_generated_and_barcodes_are_off_by_default() {
    let state = setup();
    product(&state, "P00002", 100, 0);
    let blank = |sku: &str, name: &str| { let mut input = product_input(sku, 100, 0); input["name"] = json!(name); input["barcodes"] = json!([]); input };
    let first = call(&state, "save_product", blank("", "First"))["id"].as_i64().unwrap();
    let second = call(&state, "save_product", blank("  ", "Second"))["id"].as_i64().unwrap();
    assert_eq!(call(&state, "get_product", json!({"id": first}))["sku"], "P00003");
    assert_eq!(call(&state, "get_product", json!({"id": second}))["sku"], "P00004");
    let mut edit = blank("", "First renamed"); edit["id"] = json!(first); edit["initialStock"] = json!(null);
    call(&state, "save_product", edit);
    assert_eq!(call(&state, "get_product", json!({"id": first}))["sku"], "P00003");
    assert_eq!(call(&state, "get_settings", json!({}))["products.useBarcodes"], "0");
    call(&state, "save_settings", json!({"values": {"products.useBarcodes": "1"}}));
    fail(&state, "save_settings", json!({"values": {"products.useBarcodes": "yes"}}), "errors.invalidSetting");
}

#[test]
fn stock_lists_filter_by_category_status_and_direction() {
    let state = setup();
    let drinks = call(&state, "save_category", json!({"name": "Drinks"}))["id"].as_i64().unwrap();
    let mut water = product_input("WAT", 100, 5000); water["categoryId"] = json!(drinks); water["minStock"] = json!(2000);
    let water = call(&state, "save_product", water)["id"].as_i64().unwrap();
    let mut juice = product_input("JUI", 100, 1000); juice["categoryId"] = json!(drinks); juice["minStock"] = json!(2000);
    call(&state, "save_product", juice);
    let mut soap = product_input("SOA", 100, 0); soap["minStock"] = json!(1000);
    call(&state, "save_product", soap);
    let all = call(&state, "stock_list", json!({}));
    assert_eq!(all["counts"], json!({"ok": 1, "low": 1, "out": 1}));
    assert_eq!(call(&state, "stock_list", json!({"categoryId": drinks}))["total"], 2);
    assert_eq!(call(&state, "stock_list", json!({"status": "out"}))["rows"][0]["sku"], "SOA");
    assert_eq!(call(&state, "stock_list", json!({"status": "low", "categoryId": drinks}))["rows"][0]["sku"], "JUI");
    assert_eq!(call(&state, "stock_list", json!({"lowOnly": true}))["total"], 2);
    assert_eq!(call(&state, "stock_list", json!({"categoryId": drinks}))["rows"][0]["categoryName"], "Drinks");
    fail(&state, "stock_list", json!({"status": "weird"}), "errors.invalid");
    call(&state, "stock_adjust", json!({"productId": water, "countedQty": 3000, "reason": "Broken bottles"}));
    let moves = call(&state, "stock_movements", json!({"categoryId": drinks}));
    assert_eq!(moves["counts"], json!({"in": 2, "out": 1}));
    let exits = call(&state, "stock_movements", json!({"categoryId": drinks, "direction": "out"}));
    assert_eq!(exits["total"], 1);
    assert_eq!(exits["rows"][0]["userName"], "Administrator");
    assert_eq!(call(&state, "stock_movements", json!({"query": "SOA"}))["total"], 0);
    fail(&state, "stock_movements", json!({"direction": "sideways"}), "errors.invalid");
}

#[test]
fn automatic_till_opens_rolls_over_and_takes_payments_without_a_session() {
    let state = State::memory().unwrap();
    call(&state, "create_first_admin", setup_payload());
    login(&state, "admin");
    let settings = call(&state, "get_settings", json!({}));
    assert_eq!(settings["registers.auto"], "1");
    assert_eq!(settings["printing.direct"], "0");
    let product = product(&state, "AUTO", 1000, 10000);
    let session = call(&state, "register_ensure", json!({}));
    let id = session["id"].as_i64().unwrap();
    assert_eq!(call(&state, "register_ensure", json!({}))["id"], id);
    // A stale session id from the page still lands in today's automatic session.
    call(&state, "pos_checkout", checkout(999, product, 2000, 1000, json!([{"method": "cash", "amount": 2000}])));
    call(&state, "cash_move", json!({ "sessionId": 999, "kind": "out", "amount": 500, "reason": "Courses" }));
    state.inspect(|connection| {
        assert_eq!(scalar(connection, &format!("SELECT COUNT(*) FROM payments WHERE session_id={id}")), 1);
        assert_eq!(scalar(connection, &format!("SELECT COUNT(*) FROM cash_movements WHERE session_id={id}")), 1);
    });
    // Pretend the session was opened yesterday: the next sale closes it and carries the cash over.
    state.inspect(|connection| { connection.execute("UPDATE register_sessions SET opened_at='2000-01-01 08:00:00' WHERE id=?", [id]).unwrap(); });
    call(&state, "pos_checkout", checkout(id, product, 1000, 1000, json!([{"method": "cash", "amount": 1000}])));
    state.inspect(|connection| {
        assert_eq!(scalar(connection, &format!("SELECT counted_cash FROM register_sessions WHERE id={id}")), 1500);
        assert_eq!(scalar(connection, &format!("SELECT difference FROM register_sessions WHERE id={id}")), 0);
        assert_eq!(scalar(connection, "SELECT opening_float FROM register_sessions WHERE closed_at IS NULL"), 1500);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM register_sessions"), 2);
    });
    call(&state, "save_settings", json!({ "values": { "registers.auto": "0" } }));
    fail(&state, "register_ensure", json!({}), "errors.registerManual");
    fail(&state, "save_settings", json!({ "values": { "printing.direct": "yes" } }), "errors.invalidSetting");
}

#[test]
fn login_dropdown_lists_active_users_without_secrets() {
    let state = State::memory().unwrap();
    assert_eq!(call(&state, "list_login_users", json!({})), json!([]));
    call(&state, "create_first_admin", setup_payload());
    let users = call(&state, "list_login_users", json!({}));
    assert_eq!(users, json!([{ "username": "admin", "displayName": "Administrator" }]));
}

#[test]
fn shop_without_sign_in_opens_into_owner_account_until_sign_in_is_required() {
    let state = State::memory().unwrap();
    let mut payload = setup_payload();
    payload["password"] = json!("");
    payload["requireLogin"] = json!(false);
    call(&state, "create_first_admin", payload);
    assert_eq!(call(&state, "setup_status", json!({}))["loginRequired"], json!(false));
    // No login call: the owner is signed in by itself, even after a sign-out.
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
    call(&state, "logout", json!({}));
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
    // The passwordless account cannot be signed into, and settings cannot flip sign-in behind users.manage.
    fail(&state, "login", json!({ "username": "admin", "password": "" }), "errors.invalidCredentials");
    fail(&state, "save_settings", json!({ "values": { "auth.required": "1" } }), "users.manage");
    fail(&state, "set_login_required", json!({ "required": true }), "errors.passwordRequired");
    call(&state, "set_login_required", json!({ "required": true, "password": "test-secret-123" }));
    call(&state, "logout", json!({}));
    assert_eq!(call(&state, "session", json!({})), Value::Null);
    login(&state, "admin");
}

/// A database set up by the normal build, sign-in required, then opened by the no-login build.
fn reopened_without_login() -> State { setup().without_login() }

#[test]
fn no_login_build_opens_database_that_requires_sign_in_without_changing_it() {
    let state = reopened_without_login();
    assert_eq!(call(&state, "setup_status", json!({})), json!({ "needsAdmin": false, "loginRequired": false, "noLogin": true }));
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
    // The normal build reopening this database must still ask for a password.
    assert_eq!(call(&state, "get_settings", json!({}))["auth.required"], json!("1"));
}

#[test]
fn no_login_build_creates_a_passwordless_owner_whatever_the_request_says() {
    let state = State::memory().unwrap().without_login();
    assert_eq!(call(&state, "setup_status", json!({})), json!({ "needsAdmin": true, "loginRequired": false, "noLogin": true }));
    call(&state, "create_first_admin", setup_payload());
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM users WHERE password_hash=''"), 1);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM settings WHERE key='auth.required' AND value='0'"), 1);
    });
}

#[test]
fn no_login_build_has_no_way_to_sign_in_out_or_require_it() {
    let state = reopened_without_login();
    for (command, payload) in [
        ("login", json!({ "username": "admin", "password": "test-secret-123" })),
        ("logout", json!({})),
        ("list_login_users", json!({})),
        ("set_login_required", json!({ "required": true, "password": "test-secret-123" })),
        ("change_own_password", json!({ "current": "test-secret-123", "next": "another-secret" })),
    ] {
        fail(&state, command, payload, "errors.signInUnavailable");
    }
    fail(&state, "save_settings", json!({ "values": { "auth.required": "0" } }), "users.manage");
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
}

#[test]
fn no_login_build_never_opens_into_a_limited_or_disabled_account() {
    let state = setup();
    let cashier = add_cashier(&state, "cashier");
    let second = call(&state, "save_user", json!({ "username": "second", "displayName": "Second", "roleId": 1, "active": true, "password": "test-secret-123" }))["id"].as_i64().unwrap();
    // The recorded owner is a cashier: there is no signing out of it, so an administrator is used instead.
    state.inspect(|connection| connection.execute("UPDATE settings SET value=? WHERE key='auth.ownerId'", [cashier]).unwrap());
    let state = state.without_login();
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
    // A recorded owner who is an administrator is kept.
    state.inspect(|connection| connection.execute("UPDATE settings SET value=? WHERE key='auth.ownerId'", [second]).unwrap());
    let state = state.without_login();
    assert_eq!(call(&state, "session", json!({}))["username"], json!("second"));
    state.inspect(|connection| connection.execute("UPDATE users SET active=0 WHERE id=?", [second]).unwrap());
    assert_eq!(call(&state, "session", json!({}))["username"], json!("admin"));
}

#[cfg(feature = "no-login")]
#[test]
fn no_login_feature_turns_the_mode_on() {
    assert_eq!(call(&State::memory().unwrap(), "setup_status", json!({}))["noLogin"], json!(true));
}

/// A shop from the normal build (automatic till on, one product in stock), opened by the no-registers build.
fn shop_without_registers() -> (State, i64) {
    let state = setup();
    call(&state, "save_settings", json!({ "values": { "registers.auto": "1" } }));
    let id = product(&state, "NOTILL", 500, 10_000);
    (state.without_registers(), id)
}

fn no_till_left_a_trace(state: &State) {
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM register_sessions"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM cash_movements"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM payments WHERE session_id IS NOT NULL"), 0);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM documents WHERE session_id IS NOT NULL"), 0);
    });
}

#[test]
fn no_registers_build_sells_and_refunds_without_any_till() {
    let (state, id) = shop_without_registers();
    assert_eq!(call(&state, "setup_status", json!({})), json!({ "needsAdmin": false, "loginRequired": true, "noRegisters": true }));
    let mut sale = checkout(0, id, 2000, 500, json!([{ "method": "cash", "amount": 1500 }]));
    sale.as_object_mut().unwrap().remove("sessionId");
    let sold = call(&state, "pos_checkout", sale);
    assert_eq!(sold["change"], json!(500));
    let ticket = sold["id"].as_i64().unwrap();
    let line = call(&state, "get_document", json!({ "id": ticket }))["lines"][0]["id"].as_i64().unwrap();
    call(&state, "pos_refund", json!({ "ticketId": ticket, "method": "cash", "lines": [{ "lineId": line, "qty": 2000 }] }));
    state.inspect(|connection| {
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM payments WHERE method='cash'"), 2);
        assert_eq!(scalar(connection, "SELECT stock_qty FROM products"), 10_000);
    });
    no_till_left_a_trace(&state);
}

#[test]
fn no_registers_build_ignores_a_till_sent_with_a_payment() {
    let (state, id) = shop_without_registers();
    // A till number left over from the normal build changes nothing: no session is looked up or created.
    call(&state, "pos_checkout", checkout(7, id, 1000, 500, json!([{ "method": "cash", "amount": 500 }])));
    let customer = call(&state, "save_customer", json!({ "name": "Amina" }))["id"].as_i64().unwrap();
    let mut invoice = json!({ "kind": "invoice", "date": "2026-01-10", "priceLevelId": 1, "discount": 0, "customerId": customer, "lines": [{ "productId": id, "qty": 1000, "unitPrice": 500, "discount": 0 }] });
    let invoice_id = call(&state, "save_document", invoice.take())["id"].as_i64().unwrap();
    validate(&state, invoice_id);
    call(&state, "add_payment", json!({ "documentId": invoice_id, "method": "cash", "amount": 500, "sessionId": 7 }));
    no_till_left_a_trace(&state);
}

#[test]
fn no_registers_build_pays_suppliers_without_a_drawer() {
    let (state, id) = shop_without_registers();
    let supplier = call(&state, "save_supplier", json!({ "name": "Grossiste", "phone": "0555" }))["id"].as_i64().unwrap();
    let purchase = call(&state, "save_purchase", json!({ "supplierId": supplier, "date": "2026-01-10", "lines": [{ "productId": id, "qty": 1000, "unitCost": 300 }] }))["id"].as_i64().unwrap();
    call(&state, "receive_purchase", json!({ "id": purchase, "payment": { "amount": 100, "method": "cash", "sessionId": 7 } }));
    call(&state, "pay_supplier", json!({ "supplierId": supplier, "amount": 200, "method": "cash", "sessionId": 7 }));
    no_till_left_a_trace(&state);
}

#[test]
fn no_registers_build_refuses_every_till_command() {
    let (state, _) = shop_without_registers();
    for command in ["list_registers", "save_register", "delete_register", "register_open", "register_current", "register_ensure", "cash_move", "register_close", "register_sessions", "register_report"] {
        fail(&state, command, json!({ "id": 1, "sessionId": 1, "registerId": 1 }), "errors.registersUnavailable");
    }
}

#[test]
fn no_registers_and_no_login_combine() {
    let state = setup().without_login().without_registers();
    assert_eq!(call(&state, "setup_status", json!({})), json!({ "needsAdmin": false, "loginRequired": false, "noLogin": true, "noRegisters": true }));
}

#[test]
fn normal_build_still_needs_a_till_to_sell() {
    let state = setup();
    let id = product(&state, "TILL", 500, 10_000);
    let mut sale = checkout(0, id, 1000, 500, json!([{ "method": "cash", "amount": 500 }]));
    sale.as_object_mut().unwrap().remove("sessionId");
    fail(&state, "pos_checkout", sale, "errors.invalid");
}

#[cfg(feature = "no-registers")]
#[test]
fn no_registers_feature_turns_the_mode_on() {
    assert_eq!(call(&State::memory().unwrap(), "setup_status", json!({}))["noRegisters"], json!(true));
}

#[test]
fn variants_are_generated_once_per_combination_and_sold_like_products() {
    let state = setup();
    let thickness = call(&state, "save_attribute", json!({ "name": "Epaisseur", "unit": "mm", "values": ["5", "12"] }))["id"].as_i64().unwrap();
    let face = call(&state, "save_attribute", json!({ "name": "Faces", "values": ["1F", "2F"] }))["id"].as_i64().unwrap();
    let brand = call(&state, "save_brand", json!({ "name": "BLANCO" }))["id"].as_i64().unwrap();
    let mut input = product_input("MDF", 1000, 0);
    input["initialStock"] = Value::Null;
    let parent = call(&state, "save_product", input)["id"].as_i64().unwrap();
    let axes = json!([{ "attributeId": thickness, "values": ["5", "12"] }, { "attributeId": face, "values": ["1F", "2F"] }]);
    assert_eq!(call(&state, "generate_variants", json!({ "productId": parent, "axes": axes, "brandIds": [brand] }))["created"], json!(4));
    assert_eq!(call(&state, "generate_variants", json!({ "productId": parent, "axes": axes, "brandIds": [brand] }))["created"], json!(0));
    let variants = call(&state, "search_products", json!({ "parentId": parent, "limit": 50 }));
    assert_eq!(variants["total"], json!(4));
    let first = &variants["rows"][0];
    assert_eq!(first["brandId"], json!(brand));
    assert_eq!(first["prices"], json!([{ "priceLevelId": 1, "price": 1000 }]));
    assert!(first["name"].as_str().unwrap().ends_with("BLANCO"));
    // The till lists the variants, not the item they belong to.
    let sellable = call(&state, "search_products", json!({ "query": "MDF", "sellable": true, "limit": 50 }));
    assert_eq!(sellable["total"], json!(4));
    assert_eq!(call(&state, "get_product", json!({ "id": parent }))["variantCount"], json!(4));
    fail(&state, "delete_product", json!({ "id": parent }), "errors.productHasVariants");
    // A line keeps its detail text for printing.
    let variant = first["id"].as_i64().unwrap();
    let id = call(&state, "save_document", json!({ "kind": "delivery", "date": "2026-01-02", "priceLevelId": 1, "discount": 0, "lines": [{ "productId": variant, "qty": 2079000, "unitPrice": 1000, "discount": 0, "detail": "462 Pcs × 4.50" }] }))["id"].as_i64().unwrap();
    assert_eq!(call(&state, "get_document", json!({ "id": id }))["lines"][0]["detail"], json!("462 Pcs × 4.50"));
}

#[test]
fn catalog_import_adds_only_what_is_missing() {
    let state = setup();
    let catalog = json!({
        "brands": ["SONOMA", "BLANCO"],
        "attributes": [{ "name": "Epaisseur", "unit": "mm" }, { "name": "Longueur", "unit": "cm" }],
        "categories": [
            { "name": "CTP", "unit": "pièce", "items": [{ "name": "CTP", "attributes": [{ "attribute": "Epaisseur", "values": ["3.6", "5"] }] }] },
            { "name": "Milaminé", "unit": "pièce", "items": [{ "name": "Milaminé", "attributes": [{ "attribute": "Epaisseur", "values": ["16"] }], "brands": ["SONOMA", "BLANCO", "BAROQUE"] }] },
            { "name": "Bois Rouge", "unit": "m linéaire", "qtyFormula": "Pieces * Longueur / 100", "items": [{ "name": "Bois Rouge", "attributes": [{ "attribute": "Longueur", "values": ["450", "480"] }] }] }
        ]
    });
    let first = call(&state, "import_catalog", catalog.clone());
    assert_eq!(first, json!({ "brands": 3, "categories": 3, "items": 3, "variants": 7 }));
    assert_eq!(call(&state, "import_catalog", catalog), json!({ "brands": 0, "categories": 0, "items": 0, "variants": 0 }));
    let categories = call(&state, "list_categories", json!({}));
    assert!(categories.as_array().unwrap().iter().any(|category| category["qtyFormula"] == json!("Pieces * Longueur / 100")));
    let attributes = call(&state, "list_attributes", json!({}));
    assert_eq!(attributes[0]["values"], json!(["3.6", "5", "16"]));
    let mut units = call(&state, "search_products", json!({ "limit": 50 }))["rows"].as_array().unwrap().iter().map(|row| row["unit"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    units.sort(); units.dedup();
    assert_eq!(units, ["ML", "U"]);
}

#[test]
fn stock_batch_sets_or_adds_quantities_all_or_nothing() {
    let state = setup();
    let first = product(&state, "B1", 100, 5000);
    let second = product(&state, "B2", 100, 2000);
    let third = product(&state, "B3", 100, 0);
    let counted = call(&state, "stock_batch", json!({"mode":"set","reason":"inventaire","lines":[{"productId":first,"qty":7000},{"productId":second,"qty":2000},{"productId":third,"qty":1500}]}));
    assert_eq!(counted, json!({"changed":2,"unchanged":1}));
    let added = call(&state, "stock_batch", json!({"mode":"add","reason":"arrivage","lines":[{"productId":first,"qty":-1000},{"productId":second,"qty":3000}]}));
    assert_eq!(added, json!({"changed":2,"unchanged":0}));
    state.inspect(|connection| {
        assert_eq!(scalar(connection, &format!("SELECT stock_qty FROM products WHERE id={first}")), 6000);
        assert_eq!(scalar(connection, &format!("SELECT stock_qty FROM products WHERE id={second}")), 5000);
        assert_eq!(scalar(connection, &format!("SELECT stock_qty FROM products WHERE id={third}")), 1500);
        assert_eq!(scalar(connection, "SELECT COUNT(*) FROM stock_movements WHERE reason IN ('inventaire','arrivage')"), 4);
    });
    // One bad line refuses the whole batch: nothing before it is kept.
    state.inspect(|connection| { connection.execute("UPDATE settings SET value='0' WHERE key='stock.allowNegative'", []).unwrap(); });
    fail(&state, "stock_batch", json!({"mode":"add","reason":"x","lines":[{"productId":first,"qty":1000},{"productId":third,"qty":-9000}]}), "errors.insufficientStock");
    fail(&state, "stock_batch", json!({"mode":"set","reason":"x","lines":[{"productId":first,"qty":-1}]}), "errors.invalid");
    fail(&state, "stock_batch", json!({"mode":"set","reason":"x","lines":[{"productId":first,"qty":1},{"productId":first,"qty":2}]}), "errors.invalid");
    fail(&state, "stock_batch", json!({"mode":"set","reason":" ","lines":[{"productId":first,"qty":1}]}), "errors.invalid");
    fail(&state, "stock_batch", json!({"mode":"other","reason":"x","lines":[{"productId":first,"qty":1}]}), "errors.invalid");
    state.inspect(|connection| { assert_eq!(scalar(connection, &format!("SELECT stock_qty FROM products WHERE id={first}")), 6000); });
    add_cashier(&state, "cashier");
    login(&state, "cashier");
    fail(&state, "stock_batch", json!({"mode":"set","reason":"x","lines":[{"productId":first,"qty":1}]}), "stock.adjust");
    ledger(&state);
}

#[test]
fn products_are_sold_only_in_the_four_units() {
    let state = setup();
    for (index, unit) in ["U", "ML", "M2", "M3"].iter().enumerate() {
        let mut input = product_input(&format!("UNIT-{index}"), 100, 0);
        input["unit"] = json!(unit);
        call(&state, "save_product", input);
    }
    let mut input = product_input("BAD", 100, 0);
    input["unit"] = json!("kg");
    fail(&state, "save_product", input, "errors.invalidUnit");
    fail(&state, "save_category", json!({ "name": "Wood", "unit": "planche" }), "errors.invalidUnit");
    call(&state, "save_category", json!({ "name": "Wood", "unit": "" }));
}

#[test]
fn counter_sale_attributes_are_not_generated_and_reach_the_variants() {
    let state = setup();
    let thickness = call(&state, "save_attribute", json!({ "name": "Epaisseur", "unit": "mm", "values": ["5", "12"], "dimension": "thickness" }))["id"].as_i64().unwrap();
    let choice = call(&state, "save_attribute", json!({ "name": "Choix", "values": ["1er", "2eme"], "atSale": true, "position": 1 }))["id"].as_i64().unwrap();
    let attributes = call(&state, "list_attributes", json!({}));
    assert_eq!((&attributes[0]["atSale"], &attributes[0]["dimension"]), (&json!(false), &json!("thickness")));
    assert_eq!((&attributes[1]["atSale"], &attributes[1]["dimension"]), (&json!(true), &json!("")));
    let mut input = product_input("BOARD", 1000, 0);
    input["initialStock"] = Value::Null;
    input["attributes"] = json!([{ "attributeId": choice, "value": "" }, { "attributeId": thickness, "value": "" }]);
    let parent = call(&state, "save_product", input)["id"].as_i64().unwrap();
    // A blank value is kept only for an attribute entered at the counter: that is how a product asks for it.
    assert_eq!(call(&state, "get_product", json!({ "id": parent }))["attributes"], json!([{ "attributeId": choice, "value": "" }]));
    let axes = json!([{ "attributeId": thickness, "values": ["5", "12"] }, { "attributeId": choice, "values": ["1er", "2eme"] }]);
    assert_eq!(call(&state, "generate_variants", json!({ "productId": parent, "axes": axes }))["created"], json!(2));
    let variants = call(&state, "search_products", json!({ "parentId": parent, "limit": 50 }));
    assert_eq!(variants["rows"][0]["name"], json!("BOARD 12mm"));
    assert!(variants["rows"][0]["attributes"].as_array().unwrap().contains(&json!({ "attributeId": choice, "value": "" })));
    fail(&state, "generate_variants", json!({ "productId": parent, "axes": [{ "attributeId": choice, "values": ["1er"] }] }), "errors.noVariantAxes");
}

#[test]
fn a_variant_asks_the_counter_attributes_added_to_its_item_later() {
    let state = setup();
    let choice = call(&state, "save_attribute", json!({ "name": "Choix", "atSale": true }))["id"].as_i64().unwrap();
    let mut input = product_input("BOARD", 1000, 0);
    input["initialStock"] = Value::Null;
    let parent = call(&state, "save_product", input.clone())["id"].as_i64().unwrap();
    let mut child = product_input("BOARD-1", 1000, 0);
    child["parentId"] = json!(parent);
    let child = call(&state, "save_product", child)["id"].as_i64().unwrap();
    input["id"] = json!(parent);
    input["attributes"] = json!([{ "attributeId": choice, "value": "" }]);
    call(&state, "save_product", input);
    assert_eq!(call(&state, "get_product", json!({ "id": child }))["attributes"], json!([{ "attributeId": choice, "value": "" }]));
}

#[test]
fn old_units_are_converted_to_the_four_units() {
    let mut connection = Connection::open_in_memory().unwrap();
    for sql in [
        include_str!("db/migrations/0001_init.sql"), include_str!("db/migrations/0002_insights.sql"), include_str!("db/migrations/0003_on_account.sql"),
        include_str!("db/migrations/0004_supply.sql"), include_str!("db/migrations/0005_barcode_toggle.sql"), include_str!("db/migrations/0006_simple_till_printing.sql"),
        include_str!("db/migrations/0007_setup_wizard.sql"), include_str!("db/migrations/0008_catalog_variants.sql"),
    ] { connection.execute_batch(sql).unwrap(); }
    connection.execute_batch("
        INSERT INTO categories(id,name,unit,qty_formula) VALUES (1,'Hetre','planche','Pieces * Longueur * Largeur * Epaisseur / 10000000'),(2,'Rouge','m linéaire','Pieces * Longueur / 100'),(3,'Autre','','');
        INSERT INTO products(sku,name,unit,category_id,tax_rate,cost) VALUES ('A','A','planche',1,0,0),('B','B','m linéaire',2,0,0),('C','C','kg',3,0,0),('D','D','pièce',NULL,0,0),('E','E','m²',NULL,0,0),('F','F','M3',NULL,0,0),('G','G','Mètre',NULL,0,0);
        INSERT INTO attributes(name) VALUES ('Épaisseur'),('Longueur'),('Largeur'),('Faces');
        PRAGMA user_version=8;").unwrap();
    crate::db::initialize(&mut connection).unwrap();
    let column = |sql: &str| { let mut statement = connection.prepare(sql).unwrap(); statement.query_map([], |row| row.get::<_, String>(0)).unwrap().collect::<Result<Vec<_>, _>>().unwrap() };
    assert_eq!(column("SELECT unit FROM products ORDER BY sku"), ["M3", "ML", "U", "U", "M2", "M3", "ML"]);
    assert_eq!(column("SELECT unit FROM categories ORDER BY id"), ["M3", "ML", ""]);
    assert_eq!(column("SELECT dimension FROM attributes ORDER BY id"), ["thickness", "length", "width", ""]);
}
