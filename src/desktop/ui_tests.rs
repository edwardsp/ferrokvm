use std::sync::Arc;

use eframe::egui::{self, Event};

use super::{theme, viewer::Viewer, Desktop};
use crate::{frame::Frame, state::AppState};

#[test]
fn viewer_clears_dimensions_when_stream_disappears() {
    let ctx = egui::Context::default();
    let frame = Frame {
        width: 4,
        height: 2,
        rgb: vec![180; 24],
        jpeg: Vec::new(),
        sequence: 1,
    };
    let mut viewer = Viewer::default();
    let _output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            viewer.show(ui, Some(&frame)).unwrap();
        });
    });

    let _output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            assert!(viewer.show(ui, None).unwrap().is_none());
        });
    });

    assert!(viewer.dimensions().is_none());
}

#[tokio::test]
async fn toolbar_toggles_shared_awake_state_without_forwarding_click() {
    let ctx = egui::Context::default();
    let (state, mut backend) = AppState::new("mock");
    let mut desktop = Desktop::new(
        state.clone(),
        tokio::runtime::Handle::current(),
        ctx.clone(),
        false,
    );
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, theme::MIN_WINDOW.into());
    let _warmup = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );
    let position = text_center(&output, "Keep awake: off");
    let _output = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            events: vec![
                Event::PointerMoved(position),
                Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );

    let _output = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            events: vec![Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );

    assert!(*state.jiggler.borrow());
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn desktop_keeps_video_inside_small_window_with_error() {
    let ctx = egui::Context::default();
    let (state, _backend) = AppState::new("mock");
    state.frames.send_replace(Some(Arc::new(Frame {
        width: 4,
        height: 2,
        rgb: vec![180; 24],
        jpeg: Vec::new(),
        sequence: 1,
    })));
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone(), false);
    desktop.error =
        Some("Input transport stopped. Release capture and restart the console.".into());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, theme::MIN_WINDOW.into());

    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );

    let images: Vec<_> = ctx
        .tessellate(output.shapes, output.pixels_per_point)
        .iter()
        .filter_map(|shape| match &shape.primitive {
            egui::epaint::Primitive::Mesh(mesh)
                if mesh.texture_id != egui::TextureId::default() =>
            {
                Some(mesh.calc_bounds())
            }
            _ => None,
        })
        .collect();
    assert!(!images.is_empty());
    for rect in images {
        assert!(screen.contains_rect(rect));
        assert!(rect.height() > theme::CONTROL_HEIGHT);
    }
}

fn text_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|shape| find_text(&shape.shape, label))
        .expect("action must be rendered")
}

fn find_text(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
    match shape {
        egui::Shape::Text(text) if text.galley.text() == label => {
            Some(text.pos + text.galley.size() / 2.0)
        }
        egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| find_text(shape, label)),
        _ => None,
    }
}

#[tokio::test]
async fn minimal_button_enters_video_only_without_forwarding_click() {
    let ctx = egui::Context::default();
    let (state, mut backend) = AppState::new("mock");
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone(), false);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, theme::WINDOW.into());
    let _warmup = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| desktop.draw(ctx),
    );
    let pos = text_center(&output, "Minimal view");
    for pressed in [true, false] {
        let _output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ctx| desktop.draw(ctx),
        );
    }
    assert_eq!(desktop.view, super::interaction::View::Minimal);
    assert!(!desktop.input.focused);
    tokio::task::yield_now().await;
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn compact_status_text_stays_inside_window_without_overlap() {
    let ctx = egui::Context::default();
    let (state, _backend) = AppState::new("mock");
    state.frames.send_replace(Some(Arc::new(Frame {
        width: 4,
        height: 2,
        rgb: vec![180; 24],
        jpeg: Vec::new(),
        sequence: 452,
    })));
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone(), false);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, theme::MIN_WINDOW.into());
    for mode in [
        super::interaction::Mode::Normal,
        super::interaction::Mode::Keep,
    ] {
        desktop.input.mode = mode;
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| desktop.draw(ctx),
            );
        }
        let status_top =
            text_center(&output, "Ctrl+Alt+M: minimal / full view").y - theme::CONTROL_HEIGHT;
        let mut bounds = Vec::new();
        fn collect(shape: &egui::Shape, bounds: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Text(text) => {
                    bounds.push(egui::Rect::from_min_size(text.pos, text.galley.size()))
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, bounds)),
                _ => {}
            }
        }
        for shape in &output.shapes {
            collect(&shape.shape, &mut bounds);
        }
        bounds.retain(|rect| rect.top() >= status_top);
        assert!(bounds.len() >= 3);
        for (index, rect) in bounds.iter().enumerate() {
            assert!(
                screen.contains_rect(*rect),
                "text outside compact window: {rect:?}"
            );
            for other in &bounds[index + 1..] {
                assert!(
                    !rect.intersects(*other),
                    "overlapping status text: {rect:?}, {other:?}"
                );
            }
        }
    }
}
