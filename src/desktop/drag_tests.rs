use std::sync::Arc;

use eframe::egui::{self, Event, Modifiers};

use super::{controls::Command, interaction::Input, queue::Queue};
use crate::input::PointerReport;

fn rect() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(400.0, 200.0))
}

pub(super) fn button(pressed: bool) -> Event {
    Event::PointerButton {
        pos: rect().center(),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn frame(input: &mut Input, ctx: &egui::Context, events: Vec<Event>) -> Vec<Command> {
    let mut raw = egui::RawInput {
        focused: true,
        events,
        ..Default::default()
    };
    input.prepare(ctx, &mut raw);
    let mut commands = Vec::new();
    let _output = ctx.run(raw, |ctx| commands = input.forward(ctx, Some(rect())));
    commands
}

fn reports(queue: &Queue) -> Vec<PointerReport> {
    let mut reports = Vec::new();
    while let Some(command) = queue.pop() {
        match command {
            Command::Pointer(report) | Command::Motion(report) => reports.push(report),
            other => panic!("unexpected {other:?}"),
        }
    }
    reports
}

#[test]
fn quick_drag_preserves_down_held_motion_up_in_one_frame_and_across_frames() {
    for split in [false, true] {
        let ctx = egui::Context::default();
        let mut input = Input {
            rect: Some(rect()),
            ..Default::default()
        };
        let queue = Queue::default();
        let mut events = vec![button(true)];
        events.extend(
            (0_u16..1000)
                .map(|offset| Event::PointerMoved(egui::pos2(300.0 + f32::from(offset), 200.0))),
        );
        events.push(button(false));
        let frames = if split {
            vec![
                events[..1].to_vec(),
                events[1..1001].to_vec(),
                events[1001..].to_vec(),
            ]
        } else {
            vec![events]
        };
        for events in frames {
            for command in frame(&mut input, &ctx, events) {
                queue.push(command).unwrap();
            }
        }
        let reports = reports(&queue);
        assert_eq!(
            reports
                .iter()
                .map(|report| report.buttons)
                .collect::<Vec<_>>(),
            [1, 1, 0]
        );
        assert_eq!(reports[1].x, 4095);
        assert_eq!((reports[2].x, reports[2].y), (2048, 2048));
    }
}

#[test]
fn release_outside_image_is_clamped_and_letterbox_never_starts_drag() {
    let ctx = egui::Context::default();
    let mut input = Input {
        rect: Some(rect()),
        ..Default::default()
    };
    let outside = Event::PointerButton {
        pos: egui::pos2(900.0, -40.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    };
    let commands = frame(&mut input, &ctx, vec![button(true), outside.clone()]);
    assert!(
        matches!(commands.last(), Some(Command::Pointer(report)) if report.buttons == 0 && report.x == 4095 && report.y == 0)
    );
    let Event::PointerButton {
        pos,
        button,
        modifiers,
        ..
    } = outside
    else {
        unreachable!()
    };
    assert!(frame(
        &mut input,
        &ctx,
        vec![Event::PointerButton {
            pos,
            button,
            modifiers,
            pressed: true
        }]
    )
    .is_empty());
    assert_eq!(input.held.buttons, 0);
}

#[test]
fn keyboard_order_is_preserved_between_clicks_and_motion() {
    let ctx = egui::Context::default();
    let mut input = Input {
        rect: Some(rect()),
        ..Default::default()
    };
    let commands = frame(
        &mut input,
        &ctx,
        vec![
            button(true),
            Event::Text("a".into()),
            Event::PointerMoved(rect().center()),
            button(false),
            Event::Text("b".into()),
            button(true),
            button(false),
        ],
    );
    assert!(
        matches!(commands.as_slice(), [Command::Pointer(down), Command::Keyboard(first), Command::Motion(held), Command::Pointer(up), Command::Keyboard(second), Command::Pointer(next_down), Command::Pointer(next_up)] if down.buttons == 1 && held.buttons == 1 && up.buttons == 0 && first.text == "a" && second.text == "b" && next_down.buttons == 1 && next_up.buttons == 0)
    );
}

#[test]
fn pointer_gone_releases_drag_and_retention_in_order() {
    let ctx = egui::Context::default();
    let mut input = Input {
        rect: Some(rect()),
        mode: super::interaction::Mode::Keep,
        ..Default::default()
    };
    let commands = frame(
        &mut input,
        &ctx,
        vec![
            button(true),
            Event::PointerGone,
            Event::Text("local".into()),
        ],
    );
    assert!(
        matches!(commands.as_slice(), [Command::Pointer(down), Command::Pointer(up)] if down.buttons == 1 && up.buttons == 0)
    );
    assert_eq!(input.mode, super::interaction::Mode::Normal);
    assert!(!input.focused);
}

#[test]
fn focus_loss_minimize_close_and_toggle_clear_busy_drag_queue() {
    for reason in ["focus loss", "minimize", "close", "toggle"] {
        let ctx = egui::Context::default();
        let queue = Arc::new(Queue::default());
        let mut input = Input {
            rect: Some(rect()),
            queue: Some(Arc::clone(&queue)),
            ..Default::default()
        };
        for command in frame(&mut input, &ctx, vec![button(true)]) {
            queue.push(command).unwrap();
        }
        assert!(matches!(queue.pop(), Some(Command::Pointer(report)) if report.buttons == 1));
        for _ in 0..32 {
            queue
                .push(Command::Keyboard(crate::input::KeyboardRequest {
                    text: "pending".into(),
                    ..Default::default()
                }))
                .unwrap();
        }
        let mut raw = egui::RawInput {
            focused: reason != "focus loss",
            ..Default::default()
        };
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .minimized = Some(reason == "minimize");
        input.prepare(&ctx, &mut raw);
        let _output = ctx.run(raw, |ctx| {
            match reason {
                "toggle" => input.toggle_keep(ctx),
                "close" => {
                    input.release(ctx);
                    let mut window = super::window::Window::new(ctx.clone());
                    window.queue = Some(Arc::clone(&queue));
                    let (state, _backend) = crate::state::AppState::new("mock");
                    window.quit(&state);
                }
                _ => {}
            }
            input.forward(ctx, Some(rect()));
        });
        assert!(matches!(queue.pop(), Some(Command::Reset(report)) if report.buttons == 0));
        assert!(queue.pop().is_none());
        assert_eq!(input.held.buttons, 0);
    }
}
