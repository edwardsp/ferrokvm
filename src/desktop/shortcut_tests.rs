use eframe::{
    egui::{self, CursorGrab, Event, Key, Modifiers, ViewportCommand},
    App,
};

use super::{
    controls::Command,
    interaction::{Mode, View},
    Desktop,
};
use crate::{input::PointerReport, state::AppState};

fn chord(key: Key, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat,
        modifiers: Modifiers::CTRL.plus(Modifiers::ALT),
    }
}

#[tokio::test]
async fn retention_shortcut_works_in_both_views_and_repeats_stay_local() {
    for view in [View::Full, View::Minimal] {
        let ctx = egui::Context::default();
        let (state, mut backend) = AppState::new("mock");
        let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
        desktop.view = view;
        assert_eq!(desktop.input.mode, Mode::Normal);
        for (repeat, expected) in [
            (false, Mode::Keep),
            (true, Mode::Keep),
            (false, Mode::Normal),
        ] {
            let mut raw = egui::RawInput {
                focused: true,
                events: vec![chord(Key::L, repeat), Event::Text("l".into())],
                ..Default::default()
            };
            desktop.raw_input_hook(&ctx, &mut raw);
            assert!(raw.events.is_empty());
            let output = ctx.run(raw, |_| {});
            assert_eq!(desktop.input.mode, expected);
            let grab = if expected == Mode::Keep {
                CursorGrab::Confined
            } else {
                CursorGrab::None
            };
            if !repeat {
                assert!(output.viewport_output.values().flat_map(|viewport| &viewport.commands).any(|command| matches!(command, ViewportCommand::CursorGrab(value) if *value == grab)));
            }
        }
        assert!(backend.try_recv().is_err());
    }
}

#[tokio::test]
async fn view_switch_preserves_mode_but_cancels_busy_remote_drag() {
    for mode in [Mode::Normal, Mode::Keep] {
        let ctx = egui::Context::default();
        let (state, mut backend) = AppState::new("mock");
        let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
        desktop.input.mode = mode;
        desktop
            .controls
            .send(Command::Pointer(PointerReport {
                x: 10,
                y: 20,
                buttons: 1,
                wheel: 0,
            }))
            .unwrap();
        let down = backend.recv().await.unwrap();
        let mut raw = egui::RawInput {
            focused: true,
            events: vec![chord(Key::M, false)],
            ..Default::default()
        };
        desktop.raw_input_hook(&ctx, &mut raw);
        assert_eq!(desktop.view, View::Minimal);
        assert_eq!(desktop.input.mode, mode);
        assert!(raw.events.is_empty());
        down.reply.send(Ok(())).unwrap();
        let up = backend.recv().await.unwrap();
        assert_eq!(up.packets[0].bytes()[6], 0);
        up.reply.send(Ok(())).unwrap();
        let reset = backend.recv().await.unwrap();
        reset.reply.send(Ok(())).unwrap();
        let mut repeat = egui::RawInput {
            focused: true,
            events: vec![chord(Key::M, true)],
            ..Default::default()
        };
        desktop.raw_input_hook(&ctx, &mut repeat);
        assert_eq!(desktop.view, View::Minimal);
        let mut back = egui::RawInput {
            focused: true,
            events: vec![chord(Key::M, false)],
            ..Default::default()
        };
        desktop.raw_input_hook(&ctx, &mut back);
        assert_eq!(desktop.view, View::Full);
        assert_eq!(desktop.input.mode, mode);
        let mut escape = egui::RawInput {
            focused: true,
            events: vec![chord(Key::Escape, false)],
            ..Default::default()
        };
        desktop.raw_input_hook(&ctx, &mut escape);
        assert_eq!(desktop.input.mode, Mode::Normal);
    }
}
