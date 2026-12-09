use super::{
    controls::{Command, Controls},
    queue::{Queue, CAPACITY},
};
use crate::{
    input::{KeyboardRequest, PointerReport},
    state::AppState,
};

fn report(buttons: u8, x: u16) -> PointerReport {
    PointerReport {
        x,
        y: 200,
        buttons,
        wheel: 0,
    }
}

fn key() -> Command {
    Command::Keyboard(KeyboardRequest {
        text: "a".into(),
        ..Default::default()
    })
}

#[test]
fn coalescing_stops_at_every_edge_wheel_and_keyboard() {
    let queue = Queue::default();
    queue.push(Command::Pointer(report(1, 1))).unwrap();
    for x in 2..100 {
        queue.push(Command::Motion(report(1, x))).unwrap();
    }
    queue.push(key()).unwrap();
    queue.push(Command::Motion(report(1, 100))).unwrap();
    queue
        .push(Command::Pointer(PointerReport {
            wheel: 1,
            ..report(1, 100)
        }))
        .unwrap();
    queue.push(Command::Motion(report(1, 101))).unwrap();
    queue.push(Command::Pointer(report(3, 101))).unwrap();
    queue.push(Command::Motion(report(3, 102))).unwrap();
    queue.push(Command::Pointer(report(0, 102))).unwrap();
    let mut commands = Vec::new();
    while let Some(command) = queue.pop() {
        commands.push(command);
    }
    assert!(
        matches!(commands.as_slice(), [Command::Pointer(down), Command::Motion(first), Command::Keyboard(_), Command::Motion(second), Command::Pointer(wheel), Command::Motion(third), Command::Pointer(both), Command::Motion(fourth), Command::Pointer(up)] if down.buttons == 1 && first.x == 99 && second.x == 100 && wheel.wheel == 1 && third.x == 101 && both.buttons == 3 && fourth.buttons == 3 && up.buttons == 0)
    );
}

#[test]
fn overflow_replaces_pending_actions_with_safety_release_and_blocks_new_presses() {
    let queue = Queue::default();
    queue.push(Command::Pointer(report(1, 7))).unwrap();
    queue.pop().unwrap();
    for _ in 0..CAPACITY {
        queue.push(key()).unwrap();
    }
    assert!(queue.push(Command::Pointer(report(0, 9))).is_err());
    assert!(queue.push(Command::Pointer(report(1, 10))).is_err());
    assert!(
        matches!(queue.pop(), Some(Command::Reset(release)) if release.buttons == 0 && release.x == 9)
    );
    assert!(queue.pop().is_none());
}

#[tokio::test]
async fn slow_ack_coalesces_thousands_of_moves_without_delaying_keyboard_or_release() {
    let (state, mut backend) = AppState::new("mock");
    let controls = Controls::new(state, &tokio::runtime::Handle::current());
    controls.send(Command::Pointer(report(1, 1))).unwrap();
    let down = backend.recv().await.unwrap();
    assert_eq!(down.packets[0].bytes()[6], 1);
    for x in 2..4000 {
        controls.send(Command::Motion(report(1, x))).unwrap();
    }
    controls.send(key()).unwrap();
    controls.send(Command::Pointer(report(0, 4000))).unwrap();
    assert!(backend.try_recv().is_err());
    down.reply.send(Ok(())).unwrap();
    let movement = backend.recv().await.unwrap();
    assert_eq!(
        movement.packets[0],
        crate::protocol::pointer_report(report(1, 3999)).unwrap()
    );
    movement.reply.send(Ok(())).unwrap();
    let keyboard = backend.recv().await.unwrap();
    assert_eq!(keyboard.packets[0].bytes()[3], 2);
    keyboard.reply.send(Ok(())).unwrap();
    let up = backend.recv().await.unwrap();
    assert_eq!(
        up.packets[0],
        crate::protocol::pointer_report(report(0, 4000)).unwrap()
    );
    up.reply.send(Ok(())).unwrap();
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn reset_while_ack_busy_runs_release_next_instead_of_stale_actions() {
    let (state, mut backend) = AppState::new("mock");
    let controls = Controls::new(state, &tokio::runtime::Handle::current());
    controls.send(Command::Pointer(report(1, 1))).unwrap();
    let down = backend.recv().await.unwrap();
    for _ in 0..32 {
        controls.send(key()).unwrap();
    }
    controls.queue.release_if_needed();
    down.reply.send(Ok(())).unwrap();
    let release = backend.recv().await.unwrap();
    assert_eq!(
        release.packets[0],
        crate::protocol::pointer_report(report(0, 1)).unwrap()
    );
    release.reply.send(Ok(())).unwrap();
    let keyboard_release = backend.recv().await.unwrap();
    assert_eq!(
        keyboard_release.packets,
        [crate::protocol::release_keyboard()]
    );
    keyboard_release.reply.send(Ok(())).unwrap();
}

#[tokio::test]
async fn transport_error_clears_queued_presses_and_attempts_reset() {
    let (state, mut backend) = AppState::new("mock");
    let mut controls = Controls::new(state, &tokio::runtime::Handle::current());
    controls.send(Command::Pointer(report(1, 1))).unwrap();
    let down = backend.recv().await.unwrap();
    controls.send(key()).unwrap();
    down.reply
        .send(Err(crate::error::ControlError::Device("failed".into())))
        .unwrap();
    controls.errors.changed().await.unwrap();
    let release = backend.recv().await.unwrap();
    assert_eq!(release.packets[0].bytes()[6], 0);
    release.reply.send(Ok(())).unwrap();
    let keyboard_release = backend.recv().await.unwrap();
    assert_eq!(
        keyboard_release.packets,
        [crate::protocol::release_keyboard()]
    );
    keyboard_release.reply.send(Ok(())).unwrap();
}
