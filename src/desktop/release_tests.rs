use eframe::egui::{self, CursorGrab, Event, ViewportCommand};

use super::interaction::{Input, Mode};

#[test]
fn hidden_and_minimized_windows_release_explicit_retention() {
    for minimized in [false, true] {
        let ctx = egui::Context::default();
        let mut input = Input::default();
        input.toggle_keep(&ctx);
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 360.0));
        let mut raw = egui::RawInput {
            focused: true,
            events: vec![Event::Text("ignore".into())],
            ..Default::default()
        };
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .minimized = Some(minimized);
        input.prepare(&ctx, &mut raw);
        let output = ctx.run(raw, |ctx| {
            assert!(input.forward(ctx, Some(rect), minimized).is_empty());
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
    let mut input = Input::default();
    input.focused = true;
    input.rect = Some(rect);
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
        assert!(input.forward(ctx, Some(rect), true).is_empty())
    });
}

#[test]
fn window_hide_and_quit_unconfine_immediately() {
    let ctx = egui::Context::default();
    let window = super::window::Window::new(ctx.clone());
    let (state, _backend) = crate::state::AppState::new("mock");
    for quit in [false, true] {
        let output = ctx.run(egui::RawInput::default(), |_| {
            if quit {
                window.quit(&state);
            } else {
                window.show(false);
            }
        });
        assert!(output
            .viewport_output
            .values()
            .flat_map(|viewport| &viewport.commands)
            .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::None))));
    }
}
