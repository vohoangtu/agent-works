use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Invalid(String),
    NotFound,
    Conflict(&'static str),
    /// Wrong password or no valid session (CN-52).
    Unauthorized(&'static str),
    /// Too many wrong passwords in a row.
    TooManyAttempts,
    TooLarge,
    Internal(anyhow::Error),
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

macro_rules! internal_error {
    ($($error:path),+ $(,)?) => {$(
        impl From<$error> for Error {
            fn from(error: $error) -> Self {
                Self::Internal(error.into())
            }
        }
    )+};
}

internal_error!(
    anyhow::Error,
    std::io::Error,
    rusqlite::Error,
    serde_json::Error,
    tokio::task::JoinError
);

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            Self::Invalid(message) => (StatusCode::BAD_REQUEST, message.as_str()),
            Self::NotFound => (StatusCode::NOT_FOUND, "Không tìm thấy dữ liệu."),
            Self::Conflict(message) => (StatusCode::CONFLICT, *message),
            Self::Unauthorized(message) => (StatusCode::UNAUTHORIZED, *message),
            Self::TooManyAttempts => (
                StatusCode::TOO_MANY_REQUESTS,
                "Sai mật khẩu nhiều lần. Đợi một phút rồi thử lại.",
            ),
            Self::TooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Tài liệu vượt giới hạn dung lượng.",
            ),
            Self::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Studio không xử lý được yêu cầu.",
            ),
        };
        (status, Json(json!({ "message": message }))).into_response()
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => formatter.write_str(message),
            Self::NotFound => formatter.write_str("Không tìm thấy dữ liệu."),
            Self::Conflict(message) | Self::Unauthorized(message) => formatter.write_str(message),
            Self::TooManyAttempts => formatter.write_str("Sai mật khẩu nhiều lần."),
            Self::TooLarge => formatter.write_str("Tài liệu vượt giới hạn dung lượng."),
            Self::Internal(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for Error {}
