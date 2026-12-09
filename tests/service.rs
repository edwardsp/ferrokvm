use clap::Parser;
use ferrokvm::{config::Config, input::KeyboardRequest, service::Service};
use std::time::Duration;

#[tokio::test]
async fn mock_service_produces_frames_and_stops_cleanly() {
    let config = Config::parse_from([
        "ferrokvm",
        "--backend",
        "mock",
        "--server-only",
        "--port",
        "0",
    ]);
    let service = Service::start(config).await.unwrap();
    let state = service.state.clone();
    let mut frames = state.frames.subscribe();
    let task = tokio::spawn(service.wait());
    tokio::time::timeout(Duration::from_secs(5), frames.wait_for(Option::is_some))
        .await
        .unwrap()
        .unwrap();
    state
        .keyboard(KeyboardRequest {
            text: "Hello".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(state.status.borrow().completed_commands, 1);
    state.shutdown.cancel();
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
}
