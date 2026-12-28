use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub role_id: i64,
    pub is_admin: bool,
    pub permissions: Vec<String>,
    pub language: String,
    /// The `no-registers` build: money never goes to a till.
    #[serde(skip)]
    pub no_registers: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProductPrice { pub price_level_id: i64, pub price: i64 }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductInput {
    pub id: Option<i64>, #[serde(default)] pub sku: String, pub name: String, pub unit: String,
    pub tax_rate: i64, pub cost: i64, pub min_stock: i64, pub active: bool,
    pub category_id: Option<i64>, pub barcodes: Vec<String>, pub prices: Vec<ProductPrice>,
    pub initial_stock: Option<i64>,
    #[serde(default)] pub supplier_id: Option<i64>,
    #[serde(default)] pub brand_id: Option<i64>,
    #[serde(default)] pub parent_id: Option<i64>,
    /// Attribute values of the product; None keeps the stored ones.
    #[serde(default)] pub attributes: Option<Vec<ProductAttribute>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProductAttribute { pub attribute_id: i64, pub value: String }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductRow {
    pub id: i64, pub sku: String, pub name: String, pub unit: String,
    pub tax_rate: i64, pub cost: i64, pub stock_qty: i64, pub min_stock: i64,
    pub active: bool, pub category_id: Option<i64>, pub supplier_id: Option<i64>,
    pub brand_id: Option<i64>, pub parent_id: Option<i64>, pub variant_count: i64,
    pub prices: Vec<ProductPrice>, pub barcodes: Vec<String>, pub attributes: Vec<ProductAttribute>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineInput {
    pub product_id: i64, pub qty: i64, pub unit_price: i64,
    pub discount: i64, pub tax_rate: Option<i64>,
    /// Extra text printed after the product name, such as "462 Pcs × 4.50".
    #[serde(default)] pub detail: Option<String>,
    /// The measure of one piece, in billionths of the unit; 0 for a line that is not measured.
    #[serde(default)] pub measure: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInput {
    pub id: Option<i64>, pub kind: String, pub date: String, pub customer_id: Option<i64>,
    pub price_level_id: i64, pub discount: i64, pub lines: Vec<LineInput>, pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentLine {
    pub id: i64, pub product_id: i64, pub sku: String, pub name: String, pub unit: String,
    pub qty: i64, pub unit_price: i64, pub tax_rate: i64, pub discount: i64,
    pub total_ht: i64, pub total_tax: i64, pub total_ttc: i64,
    pub detail: String,
    pub measure: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: i64, pub kind: String, pub status: String, pub number: Option<String>, pub date: String,
    pub customer_id: Option<i64>, pub price_level_id: i64, pub discount: i64,
    pub total_ht: i64, pub total_tax: i64, pub total_ttc: i64, pub paid: i64,
    pub lines: Vec<DocumentLine>, pub note: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentInput { pub method: String, pub amount: i64 }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutInput {
    #[serde(default)] pub session_id: Option<i64>, pub customer_id: Option<i64>, pub price_level_id: i64,
    pub discount: i64, pub lines: Vec<LineInput>, pub payments: Vec<PaymentInput>,
    #[serde(default)] pub on_account: bool, #[serde(default)] pub due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSession {
    pub id: i64, pub register_id: i64, pub user_id: i64, pub opening_float: i64, pub opened_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Register { pub id: i64, pub name: String, pub active: bool, pub is_default: bool, pub open_session: Option<OpenSession> }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintData {
    pub document: Document,
    pub company: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer: Option<serde_json::Value>,
}