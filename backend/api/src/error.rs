use axum::{http::StatusCode, Json};
use serde_json::{json, Value};

use crate::repo::RepoError;

pub type ApiError = (StatusCode, Json<Value>);
pub type ApiResult<T> = Result<T, ApiError>;

pub fn api_error(status: StatusCode, code: &str, message: &str) -> ApiError {
    (
        status,
        Json(json!({
            "error": code,
            "message": message,
            "status": status.as_u16()
        })),
    )
}

pub fn repo_err_to_api(err: RepoError) -> ApiError {
    match err {
        RepoError::NotFound(msg) => api_error(StatusCode::NOT_FOUND, "not_found", &msg),
        RepoError::DuplicateSubmission(k) => api_error(
            StatusCode::CONFLICT,
            "duplicate_submission",
            &format!("Duplicate submission for {k}"),
        ),
        RepoError::InvalidData(msg) => api_error(StatusCode::BAD_REQUEST, "invalid_data", &msg),
        RepoError::Database(e) => {
            eprintln!("Database error: {e}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                "Internal persistence error",
            )
        }
        RepoError::Migration(e) => {
            eprintln!("Migration error: {e}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "migration_error",
                "Internal migration error",
            )
        }
    }
}
