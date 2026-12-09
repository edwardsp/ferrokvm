use eframe::egui::{self, CursorGrab, Event, ViewportCommand};

use super::interaction::{Input, Mode};

#[test]
fn focus_loss_and_minimized_windows_release_explicit_retention() {
    for minimized in [false, true] {
        let ctx = egui::Context::default();
        let mut input = Input::default();
        input.toggle_keep(&ctx);
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 360.0));
        let mut raw = egui::RawInput {
            focused: minimized,
            events: vec![Event::Text("ignore".into())],
            ..Default::default()
        };
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .minimized = Some(minimized);
        input.prepare(&ctx, &mut raw);
        let output = ctx.run(raw, |ctx| {
            assert!(input.forward(ctx, Some(rect)).is_empty());
        });
        assert_eq!(input.mode, Mode::Normal);
        assert!(!input.focused);
        assert!(output
            .viewport_output
            .values()
            .flat_map(|viewport| &viewport.commands)
            .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::None))));
    }
}

#[test]
fn pointer_leaving_video_prevents_keyboard_dispatch_in_same_frame() {
    let ctx = egui::Context::default();
    let rect = egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(640.0, 360.0));
    let mut input = Input {
        focused: true,
        rect: Some(rect),
        ..Default::default()
    };
    let mut raw = egui::RawInput {
        focused: true,
        events: vec![
            Event::PointerMoved(egui::pos2(50.0, 50.0)),
            Event::Text("local".into()),
        ],
        ..Default::default()
    };
    input.prepare(&ctx, &mut raw);
    assert!(raw
        .events
        .iter()
        .any(|event| matches!(event, Event::Text(_))));
    let _output = ctx.run(raw, |ctx| {
        assert!(input.forward(ctx, Some(rect)).is_empty())
    });
}

#[test]
fn window_quit_unconfines_immediately_and_cancels_shutdown() {
    let ctx = egui::Context::default();
    let window = super::window::Window::new(ctx.clone());
    let (state, _backend) = crate::state::AppState::new("mock");
    let output = ctx.run(egui::RawInput::default(), |_| window.quit(&state));
    assert!(state.shutdown.is_cancelled());
    let commands: Vec<_> = output
        .viewport_output
        .values()
        .flat_map(|viewport| &viewport.commands)
        .collect();
    assert!(commands
        .iter()
        .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::None))));
    assert!(commands
        .iter()
        .any(|command| matches!(command, ViewportCommand::Close)));
}
