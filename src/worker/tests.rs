use super::*;
use crate::input::KeyboardRequest;
use std::sync::{Arc, Mutex};

struct Recorder(Arc<Mutex<Vec<Packet>>>);
impl Transport for Recorder {
    fn send(&mut self, packet: &Packet) -> Result<(), ControlError> {
        self.0.lock().unwrap().push(packet.clone());
        Ok(())
    }
}

#[tokio::test]
async fn keep_awake_does_not_release_mouse_during_drag() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let (state, commands) = AppState::new("mock");
    let task = tokio::spawn(run(Recorder(Arc::clone(&records)), commands, state.clone()));
    state
        .pointer_report(crate::input::PointerReport {
            x: 100,
            y: 100,
            buttons: 1,
            wheel: 0,
        })
        .await
        .unwrap();
    state.jiggle(vec![protocol::release_mouse()]).await.unwrap();
    assert_eq!(records.lock().unwrap().len(), 1);
    assert_eq!(state.status.borrow().mouse_buttons, 1);
    state
        .pointer_report(crate::input::PointerReport {
            x: 200,
            y: 100,
            buttons: 0,
            wheel: 0,
        })
        .await
        .unwrap();
    state.jiggle(vec![protocol::release_mouse()]).await.unwrap();
    assert_eq!(records.lock().unwrap().len(), 3);
    state.shutdown.cancel();
    task.await.unwrap().unwrap();
}

#[tokio::test]
async fn worker_preserves_batches_and_releases_on_shutdown() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let (state, commands) = AppState::new("mock");
    let task = tokio::spawn(run(Recorder(Arc::clone(&records)), commands, state.clone()));
    let request = KeyboardRequest {
        text: "A".into(),
        ..Default::default()
    };
    let expected = protocol::keyboard(&request).unwrap();
    state.keyboard(request).await.unwrap();
    state.shutdown.cancel();
    task.await.unwrap().unwrap();
    let packets = records.lock().unwrap();
    assert_eq!(packets[..2], expected);
    assert_eq!(
        packets[2..],
        [protocol::release_keyboard(), protocol::release_mouse()]
    );
    assert_eq!(state.status.borrow().completed_commands, 1);
}

struct FailingTransport;
impl Transport for FailingTransport {
    fn send(&mut self, _packet: &Packet) -> Result<(), ControlError> {
        Err(ControlError::Device("test disconnect".into()))
    }
}

#[tokio::test]
async fn transport_failure_stops_controller() {
    let (state, commands) = AppState::new("mock");
    let task = tokio::spawn(run(FailingTransport, commands, state.clone()));
    assert!(state.keyboard(KeyboardRequest::default()).await.is_err());
    assert!(task.await.unwrap().is_err());
    assert!(state.shutdown.is_cancelled());
    assert!(state.status.borrow().last_error.is_some());
}

#[tokio::test]
async fn dropped_caller_does_not_send_queued_input() {
    let records = Arc::new(Mutex::new(Vec::new()));
    let (state, commands) = AppState::new("mock");
    let (reply, response) = tokio::sync::oneshot::channel();
    let (sender, mut receiver) = mpsc::channel(1);
    sender
        .send(Command {
            packets: vec![protocol::release_keyboard()],
            pause: Duration::ZERO,
            jiggler: false,
            reply,
        })
        .await
        .unwrap();
    drop(response);
    let command = receiver.recv().await.unwrap();
    drop(commands);
    sender.send(command).await.unwrap();
    drop(sender);
    run(Recorder(Arc::clone(&records)), receiver, state)
        .await
        .unwrap();
    assert_eq!(records.lock().unwrap().len(), 2);
}
