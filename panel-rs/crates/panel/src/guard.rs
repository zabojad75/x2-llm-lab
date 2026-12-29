//! Request guards (panel.py `guard_host` / `guard_write`) + FastAPI-style errors.

use crate::AppState;
use axum::Json;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

/// FastAPI HTTPException shape: `{"detail": "..."}` with the given status.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub detail: String,
}

impl ApiError {
    pub fn new(status: u16, detail: impl Into<String>) -> Self {
        ApiError {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            detail: detail.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "detail": self.detail }))).into_response()
    }
}

/// Middleware for the panel-owned `/api/*` routes only (DNS-rebinding guard):
/// only requests addressed to the panel itself are answered.
pub async fn guard_host(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if st.cfg.allowed_hosts.contains(&host) {
        next.run(req).await
    } else {
        ApiError::new(403, "forbidden host").into_response()
    }
}

/// State-changing routes: POST + custom `X-LLMNPU: 1` header (forces a CORS
/// preflight cross-site pages can never pass).
pub fn require_write(method: &Method, headers: &HeaderMap) -> Result<(), ApiError> {
    if *method == Method::POST && headers.get("x-llmnpu").and_then(|v| v.to_str().ok()) == Some("1")
    {
        Ok(())
    } else {
        Err(ApiError::new(
            403,
            "state-changing call needs POST + X-LLMNPU: 1 header",
        ))
    }
}
