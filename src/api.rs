use crate::{
    error::ControlError,
    input::{KeyboardRequest, MouseRequest},
    state::{AppState, ControllerStatus},
};
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/frame", get(frame))
        .route("/api/v1/status", get(status))
        .route("/api/v1/mouse", post(mouse))
        .route("/api/v1/keyboard", post(keyboard))
        .route("/api/v1/jiggler", post(jiggler))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(middleware::from_fn(local_requests))
        .with_state(state)
}

async fn local_requests(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    let host_valid = host.is_some_and(|host| {
        let name = host.split(':').next().unwrap_or_default();
        name == "127.0.0.1" || name == "localhost"
    });
    // Reject browser callers and rebinding hosts before any control action.
    if !host_valid
        || request.headers().contains_key(header::ORIGIN)
        || request
            .headers()
            .get("sec-fetch-site")
            .is_some_and(|value| value != "none")
    {
        return (StatusCode::FORBIDDEN, "local non-browser clients only").into_response();
    }
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        "x-content-type-options",
        header::HeaderValue::from_static("nosniff"),
    );
    response
}

async fn frame(State(state): State<AppState>) -> Response {
    let Some(frame) = state.frames.borrow().clone() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "no video frame available").into_response();
    };
    // Raw-format frames encode their JPEG only when first requested.
    match tokio::task::spawn_blocking(move || frame.jpeg().map(<[u8]>::to_vec)).await {
        Ok(Ok(jpeg)) => ([(header::CONTENT_TYPE, "image/jpeg")], Body::from(jpeg)).into_response(),
        Ok(Err(error)) => (StatusCode::INTERNAL_SERVER_ERROR, error).into_response(),
        Err(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response(),
    }
}

#[derive(Serialize)]
struct Status {
    backend: &'static str,
    jiggler_enabled: bool,
    frame_sequence: Option<u64>,
    controller: ControllerStatus,
}

async fn status(State(state): State<AppState>) -> Json<Status> {
    Json(Status {
        backend: state.backend,
        jiggler_enabled: *state.jiggler.borrow(),
        frame_sequence: state.frames.borrow().as_ref().map(|frame| frame.sequence),
        controller: state.status.borrow().clone(),
    })
}

async fn mouse(
    State(state): State<AppState>,
    Json(request): Json<MouseRequest>,
) -> Result<StatusCode, ApiError> {
    state.mouse(request).await?;
    Ok(StatusCode::OK)
}

async fn keyboard(
    State(state): State<AppState>,
    Json(request): Json<KeyboardRequest>,
) -> Result<StatusCode, ApiError> {
    state.keyboard(request).await?;
    Ok(StatusCode::OK)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JigglerRequest {
    enabled: bool,
}

async fn jiggler(
    State(state): State<AppState>,
    Json(request): Json<JigglerRequest>,
) -> Result<StatusCode, ApiError> {
    if state.shutdown.is_cancelled() {
        return Err(ControlError::Stopped.into());
    }
    state.jiggler.send_replace(request.enabled);
    Ok(StatusCode::OK)
}

struct ApiError(ControlError);

impl From<ControlError> for ApiError {
    fn from(error: ControlError) -> Self {
        Self(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            ControlError::Invalid(_) => StatusCode::BAD_REQUEST,
            ControlError::Busy => StatusCode::TOO_MANY_REQUESTS,
            ControlError::Stopped | ControlError::Device(_) => StatusCode::SERVICE_UNAVAILABLE,
        };
        (
            status,
            Json(serde_json::json!({"error": self.0.to_string()})),
        )
            .into_response()
    }
}
