use super::*;
use http_body_util::BodyExt;
use tower::ServiceExt;

fn request(path: &str, body: &str) -> Request {
    Request::builder()
        .method("POST")
        .uri(path)
        .header("host", "127.0.0.1:8080")
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

#[tokio::test]
async fn mouse_waits_for_transport_completion() {
    let (state, mut commands) = AppState::new("mock");
    let task = tokio::spawn(router(state).oneshot(request(
        "/api/v1/mouse",
        r#"{"x":100,"y":200,"mode":"relative","click":"left"}"#,
    )));
    let command = commands.recv().await.unwrap();
    assert!(!task.is_finished());
    command.reply.send(Ok(())).unwrap();
    assert_eq!(task.await.unwrap().unwrap().status(), StatusCode::OK);
}

#[tokio::test]
async fn transport_failure_is_not_reported_as_success() {
    let (state, mut commands) = AppState::new("mock");
    let task = tokio::spawn(router(state).oneshot(request("/api/v1/keyboard", r#"{"text":"Hi"}"#)));
    commands
        .recv()
        .await
        .unwrap()
        .reply
        .send(Err(ControlError::Device("disconnected".into())))
        .unwrap();
    assert_eq!(
        task.await.unwrap().unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn invalid_mouse_never_enters_queue() {
    let (state, mut commands) = AppState::new("mock");
    let response = router(state)
        .oneshot(request(
            "/api/v1/mouse",
            r#"{"x":-1,"y":0,"mode":"absolute"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(commands.try_recv().is_err());
}

#[tokio::test]
async fn browser_origin_is_rejected() {
    let (state, _commands) = AppState::new("mock");
    let mut request = request("/api/v1/jiggler", r#"{"enabled":true}"#);
    request
        .headers_mut()
        .insert(header::ORIGIN, "https://example.com".parse().unwrap());
    let response = router(state.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(!*state.jiggler.borrow());
}

#[tokio::test]
async fn rebinding_host_is_rejected() {
    let (state, _commands) = AppState::new("mock");
    let mut request = request("/api/v1/jiggler", r#"{"enabled":true}"#);
    request
        .headers_mut()
        .insert(header::HOST, "attacker.example:8080".parse().unwrap());
    assert_eq!(
        router(state).oneshot(request).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn frame_returns_shared_jpeg() {
    let (state, _commands) = AppState::new("mock");
    let frame = crate::frame::Frame::from_rgba(1, 1, vec![255, 0, 0, 255], 1).unwrap();
    let expected = frame.jpeg().unwrap().to_vec();
    state.frames.send_replace(Some(std::sync::Arc::new(frame)));
    let request = Request::builder()
        .uri("/api/v1/frame")
        .header("host", "localhost")
        .body(Body::empty())
        .unwrap();
    let response = router(state).oneshot(request).await.unwrap();
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/jpeg");
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        expected
    );
}

#[tokio::test]
async fn missing_frame_returns_unavailable() {
    let (state, _commands) = AppState::new("mock");
    let request = Request::builder()
        .uri("/api/v1/frame")
        .header("host", "localhost")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        router(state).oneshot(request).await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[tokio::test]
async fn jiggler_toggle_updates_shared_state() {
    let (state, _commands) = AppState::new("mock");
    let response = router(state.clone())
        .oneshot(request("/api/v1/jiggler", r#"{"enabled":true}"#))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(*state.jiggler.borrow());
}
