use std::sync::Arc;

use eframe::egui::{self, Event, Key, Modifiers};

use super::{controls, keyboard, theme, viewer::Viewer, Desktop};
use crate::{frame::Frame, state::AppState};

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn text_is_sent_once_when_egui_also_reports_key() {
    let events = [key(Key::A, Modifiers::NONE), Event::Text("a".into())];
    let requests = keyboard::requests(&events);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].text, "a");
    assert!(requests[0].keys.is_empty());
}

#[test]
fn punctuation_is_sent_once_when_text_is_present() {
    let events = [key(Key::Comma, Modifiers::NONE), Event::Text(",".into())];
    let requests = keyboard::requests(&events);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].text, ",");
}

#[test]
fn shortcuts_and_special_keys_use_usb_hid() {
    let events = [
        key(Key::A, Modifiers::CTRL),
        key(Key::ArrowLeft, Modifiers::NONE),
    ];
    let requests = keyboard::requests(&events);
    assert_eq!(requests[0].keys, [4]);
    assert!(matches!(
        requests[0].modifiers.as_slice(),
        [crate::input::Modifier::Ctrl]
    ));
    assert_eq!(requests[1].keys, [0x50]);
}

#[test]
fn paste_avoids_duplicate_shortcut() {
    let requests =
        keyboard::requests(&[key(Key::V, Modifiers::CTRL), Event::Paste("hello".into())]);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].text, "hello");
}

#[test]
fn pointer_maps_displayed_image_and_rejects_letterbox() {
    let rect = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(400.0, 200.0));
    let request = controls::pointer(rect, egui::pos2(300.0, 200.0)).unwrap();
    assert_eq!((request.x, request.y), (2048, 2048));
    assert!(controls::pointer(rect, egui::pos2(50.0, 200.0)).is_none());
}

#[test]
fn click_edges_and_wheel_are_held_pointer_reports() {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
    let events = [
        Event::PointerButton {
            pos: rect.center(),
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: rect.center(),
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -1.0),
            modifiers: Modifiers::NONE,
        },
    ];
    let mut pointer = super::pointer::Pointer::default();
    let commands: Vec<_> = events
        .iter()
        .filter_map(|event| pointer.event(event, rect, Some(rect.center())))
        .collect();
    assert_eq!(commands.len(), 3);
    assert!(matches!(&commands[0], controls::Command::Pointer(report) if report.buttons == 2));
    assert!(matches!(&commands[1], controls::Command::Pointer(report) if report.buttons == 0));
    assert!(
        matches!(&commands[2], controls::Command::Pointer(report) if report.wheel == -1 && report.buttons == 0)
    );
}

#[test]
fn viewer_emits_textured_mesh_with_preserved_aspect() {
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let frame = Frame {
        width: 4,
        height: 2,
        rgb: vec![180; 24],
        jpeg: Vec::new(),
        sequence: 1,
    };
    let mut viewer = Viewer::default();
    let mut rect = None;
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            rect = viewer.show(ui, Some(&frame)).unwrap();
        });
    });
    let rect = rect.unwrap();
    assert!((rect.width() / rect.height() - 2.0).abs() < 0.001);
    assert!(!output.textures_delta.set.is_empty());
    assert!(!ctx
        .tessellate(output.shapes, output.pixels_per_point)
        .is_empty());
}

#[test]
fn viewer_rejects_malformed_rgb_without_panicking() {
    let ctx = egui::Context::default();
    let frame = Frame {
        width: 4,
        height: 2,
        rgb: vec![0; 3],
        jpeg: Vec::new(),
        sequence: 1,
    };
    let mut viewer = Viewer::default();
    let mut result = Ok(None);
    let _output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            result = viewer.show(ui, Some(&frame));
        });
    });
    assert!(result.is_err());
}

#[tokio::test]
async fn desktop_draws_without_display_and_sends_nothing_before_video_focus() {
    let ctx = egui::Context::default();
    let (state, mut commands) = AppState::new("mock");
    state.frames.send_replace(Some(Arc::new(Frame {
        width: 4,
        height: 2,
        rgb: vec![180; 24],
        jpeg: Vec::new(),
        sequence: 1,
    })));
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events: vec![Event::Text("do not send".into())],
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );
    assert!(commands.try_recv().is_err());
    assert!(!ctx
        .tessellate(output.shapes, output.pixels_per_point)
        .is_empty());
}

#[tokio::test]
async fn capture_releases_when_focus_is_lost() {
    use eframe::App;
    let ctx = egui::Context::default();
    let (state, _commands) = AppState::new("mock");
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
    desktop.input.toggle_keep(&ctx);
    let mut input = egui::RawInput {
        focused: false,
        events: vec![Event::Text("ignore".into())],
        ..Default::default()
    };
    desktop.raw_input_hook(&ctx, &mut input);
    assert_eq!(desktop.input.mode, super::interaction::Mode::Normal);
    assert!(!desktop.input.focused);
}

#[tokio::test]
async fn captured_special_keys_do_not_reach_local_widgets() {
    use eframe::App;
    let ctx = egui::Context::default();
    let (state, _commands) = AppState::new("mock");
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
    desktop.input.toggle_keep(&ctx);
    let mut input = egui::RawInput {
        focused: true,
        events: vec![key(Key::Tab, Modifiers::NONE)],
        ..Default::default()
    };
    desktop.raw_input_hook(&ctx, &mut input);
    assert!(input.events.is_empty());
    let mut commands = Vec::new();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0));
    let _output = ctx.run(input, |ctx| {
        commands = desktop.input.forward(ctx, Some(rect))
    });
    assert!(
        matches!(commands.as_slice(), [controls::Command::Keyboard(request)] if request.keys == [0x2b])
    );
}

#[tokio::test]
async fn control_errors_are_reported_after_backend_ack() {
    let (state, mut backend) = AppState::new("mock");
    let mut controls = controls::Controls::new(state, &tokio::runtime::Handle::current());
    controls
        .send(controls::Command::Keyboard(crate::input::KeyboardRequest {
            keys: vec![4],
            ..Default::default()
        }))
        .unwrap();
    let command = backend.recv().await.unwrap();
    command
        .reply
        .send(Err(crate::error::ControlError::Device(
            "test rejection".into(),
        )))
        .unwrap();
    controls.errors.changed().await.unwrap();
    assert!(controls
        .errors
        .borrow()
        .as_ref()
        .unwrap()
        .contains("test rejection"));
}
