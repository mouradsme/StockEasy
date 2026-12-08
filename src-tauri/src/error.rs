use serde::Serialize;
use serde_json::Value;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl AppError {
    pub fn new(code: &str, message: &str) -> Self {
        Self { code: code.into(), message: message.into(), params: None }
    }
    pub fn invalid(message: &str) -> Self { Self::new("invalid", message) }
    pub fn conflict(message: &str) -> Self { Self::new("conflict", message) }
    pub fn missing() -> Self { Self::new("not_found", "errors.notFound") }
    pub fn denied(permission: &str) -> Self { Self::new("denied", permission) }
    pub fn internal() -> Self { Self::new("internal", "errors.internal") }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        match error {
            rusqlite::Error::QueryReturnedNoRows => Self::missing(),
            rusqlite::Error::SqliteFailure(ref failure, _) if failure.code == rusqlite::ErrorCode::ConstraintViolation => Self::conflict("errors.constraint"),
            _ => Self::new("db", "errors.database"),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(_: serde_json::Error) -> Self { Self::invalid("errors.invalid") }
}