use std::sync::Arc;

use eframe::egui::{self, CursorGrab, ViewportCommand};

use super::{
    controls::Command,
    interaction::{Mode, View},
    queue::Queue,
    Desktop,
};
use crate::{input::PointerReport, state::AppState};

#[tokio::test]
async fn video_decoding_follows_minimised_and_unmapped_window() {
    let ctx = egui::Context::default();
    let (state, _backend) = AppState::new("mock");
    let mut desktop = Desktop::new(
        state.clone(),
        tokio::runtime::Handle::current(),
        ctx.clone(),
    );
    let run = |desktop: &mut Desktop, minimized: bool| {
        let mut raw = egui::RawInput::default();
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .minimized = Some(minimized);
        let _output = ctx.run(raw, |ctx| desktop.lifecycle(ctx));
    };

    run(&mut desktop, false);
    assert!(*state.display.borrow());
    run(&mut desktop, true);
    assert!(!*state.display.borrow());
    desktop.mapped = false;
    run(&mut desktop, false);
    assert!(!*state.display.borrow(), "unmapped (hidden i3 workspace)");
    desktop.mapped = true;
    run(&mut desktop, false);
    assert!(*state.display.borrow());
}

#[tokio::test]
async fn close_quits_without_cancelling_native_close_and_releases_capture() {
    for view in [View::Full, View::Minimal] {
        let ctx = egui::Context::default();
        let (state, _backend) = AppState::new("mock");
        let mut desktop = Desktop::new(
            state.clone(),
            tokio::runtime::Handle::current(),
            ctx.clone(),
        );
        desktop.view = view;
        desktop.input.toggle_keep(&ctx);
        let mut raw = egui::RawInput {
            focused: true,
            ..Default::default()
        };
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .events
            .push(egui::ViewportEvent::Close);

        let output = ctx.run(raw, |ctx| desktop.lifecycle(ctx));

        assert!(state.shutdown.is_cancelled());
        assert_eq!(desktop.input.mode, Mode::Normal);
        assert!(!desktop.input.focused);
        let commands: Vec<_> = output
            .viewport_output
            .values()
            .flat_map(|viewport| &viewport.commands)
            .collect();
        assert!(!commands.iter().any(|command| matches!(
            command,
            ViewportCommand::CancelClose | ViewportCommand::Visible(false)
        )));
        assert!(commands
            .iter()
            .any(|command| matches!(command, ViewportCommand::Close)));
        assert!(commands
            .iter()
            .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::None))));
    }
}

#[tokio::test]
async fn minimizing_releases_capture_and_busy_drag_without_hiding_or_quitting() {
    for view in [View::Full, View::Minimal] {
        let ctx = egui::Context::default();
        let (state, _backend) = AppState::new("mock");
        let mut desktop = Desktop::new(
            state.clone(),
            tokio::runtime::Handle::current(),
            ctx.clone(),
        );
        desktop.view = view;
        desktop.input.toggle_keep(&ctx);
        let queue = Arc::new(Queue::default());
        queue
            .push(Command::Pointer(PointerReport {
                x: 100,
                y: 200,
                buttons: 1,
                wheel: 0,
            }))
            .unwrap();
        assert!(matches!(queue.pop(), Some(Command::Pointer(_))));
        desktop.input.queue = Some(Arc::clone(&queue));
        desktop.input.held.buttons = 1;
        let mut raw = egui::RawInput {
            focused: true,
            ..Default::default()
        };
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .minimized = Some(true);

        let output = ctx.run(raw, |ctx| desktop.lifecycle(ctx));

        assert!(!state.shutdown.is_cancelled());
        assert_eq!(desktop.input.mode, Mode::Normal);
        assert!(!desktop.input.focused);
        assert_eq!(desktop.input.held.buttons, 0);
        assert!(matches!(queue.pop(), Some(Command::Reset(report)) if report.buttons == 0));
        let commands: Vec<_> = output
            .viewport_output
            .values()
            .flat_map(|viewport| &viewport.commands)
            .collect();
        assert!(!commands.iter().any(|command| matches!(
            command,
            ViewportCommand::Visible(false)
                | ViewportCommand::Minimized(false)
                | ViewportCommand::Close
        )));
        assert!(commands
            .iter()
            .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::None))));
    }
}
