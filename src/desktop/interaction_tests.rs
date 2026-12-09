use std::sync::Arc;

use eframe::{
    egui::{self, CursorGrab, Event, Key, Modifiers, ViewportCommand},
    App,
};

use super::{
    interaction::{Mode, View},
    Desktop,
};
use crate::{frame::Frame, state::AppState};

fn setup() -> (
    egui::Context,
    Desktop,
    tokio::sync::mpsc::Receiver<crate::state::Command>,
) {
    let ctx = egui::Context::default();
    let (state, backend) = AppState::new("mock");
    state.frames.send_replace(Some(Arc::new(Frame {
        width: 4,
        height: 2,
        rgb: vec![180; 24],
        jpeg: Vec::new(),
        sequence: 1,
    })));
    let mut desktop = Desktop::new(state, tokio::runtime::Handle::current(), ctx.clone());
    render(&mut desktop, Vec::new());
    render(&mut desktop, Vec::new());
    (ctx, desktop, backend)
}

fn render(desktop: &mut Desktop, events: Vec<Event>) -> egui::FullOutput {
    let ctx = desktop.window.ctx.clone();
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        focused: true,
        events,
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .inner_rect = input.screen_rect;
    desktop.raw_input_hook(&ctx, &mut input);
    ctx.run(input, |ctx| desktop.draw(ctx))
}

fn click(pos: egui::Pos2) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }
}

fn chord(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL.plus(Modifiers::ALT),
    }
}

fn viewport_commands(output: &egui::FullOutput) -> Vec<&ViewportCommand> {
    output
        .viewport_output
        .values()
        .flat_map(|viewport| &viewport.commands)
        .collect()
}

#[tokio::test]
async fn normal_click_focus_and_typing_reach_backend_without_grab() {
    let (_ctx, mut desktop, mut backend) = setup();
    let center = desktop.input.rect.unwrap().center();
    let output = render(&mut desktop, vec![click(center), Event::Text("a".into())]);
    assert_eq!(desktop.input.mode, Mode::Normal);
    assert!(desktop.input.focused);
    assert!(!viewport_commands(&output).iter().any(|command| matches!(
        command,
        ViewportCommand::CursorGrab(CursorGrab::Confined | CursorGrab::Locked)
    )));
    let mouse = backend.recv().await.unwrap();
    assert_eq!(mouse.packets.len(), 1);
    assert_eq!(mouse.packets[0].bytes()[6], 1);
    mouse.reply.send(Ok(())).unwrap();
    let keyboard = backend.recv().await.unwrap();
    assert_eq!(
        keyboard.packets,
        crate::protocol::keyboard(&crate::input::KeyboardRequest {
            text: "a".into(),
            ..Default::default()
        })
        .unwrap()
    );
    keyboard.reply.send(Ok(())).unwrap();
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn pointer_exit_stops_typing_without_locking() {
    let (_ctx, mut desktop, mut backend) = setup();
    desktop.input.focused = true;
    let center = desktop.input.rect.unwrap().center();
    let mut initial = egui::RawInput {
        focused: true,
        events: vec![Event::PointerMoved(center)],
        ..Default::default()
    };
    desktop.raw_input_hook(&desktop.window.ctx.clone(), &mut initial);
    let ctx = desktop.window.ctx.clone();
    let _output = ctx.run(initial, |ctx| {
        desktop.input.forward(ctx, desktop.input.rect);
    });
    render(
        &mut desktop,
        vec![Event::PointerGone, Event::Text("ignore".into())],
    );
    let ctx = desktop.window.ctx.clone();
    let mut input = egui::RawInput {
        focused: true,
        events: vec![Event::Text("local".into())],
        ..Default::default()
    };
    desktop.raw_input_hook(&ctx, &mut input);
    assert_eq!(input.events, vec![Event::Text("local".into())]);
    let output = ctx.run(input, |ctx| desktop.draw(ctx));
    assert!(!viewport_commands(&output).iter().any(|command| matches!(
        command,
        ViewportCommand::CursorGrab(CursorGrab::Confined | CursorGrab::Locked)
    )));
    tokio::task::yield_now().await;
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn local_click_then_text_does_not_forward_even_in_keep_mode() {
    let (ctx, mut desktop, mut backend) = setup();
    desktop.input.toggle_keep(&ctx);
    render(&mut desktop, Vec::new());
    render(
        &mut desktop,
        vec![click(egui::pos2(1.0, 1.0)), Event::Text("local".into())],
    );
    tokio::task::yield_now().await;
    assert!(!desktop.input.focused);
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn explicit_keep_and_release_emit_cursor_commands() {
    let (ctx, mut desktop, mut backend) = setup();
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        desktop.input.toggle_keep(ctx)
    });
    assert!(viewport_commands(&output)
        .iter()
        .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::Confined))));
    let output = render(
        &mut desktop,
        vec![chord(Key::Escape), Event::Text("ignore".into())],
    );
    assert_eq!(desktop.input.mode, Mode::Normal);
    assert!(!desktop.input.focused);
    assert!(viewport_commands(&output)
        .iter()
        .any(|command| matches!(command, ViewportCommand::CursorGrab(CursorGrab::None))));
    tokio::task::yield_now().await;
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn minimal_shortcut_toggles_both_ways_locally_and_restores_size() {
    let (ctx, mut desktop, mut backend) = setup();
    desktop.input.toggle_keep(&ctx);
    render(&mut desktop, Vec::new());
    let output = render(&mut desktop, vec![chord(Key::M), Event::Text("m".into())]);
    assert_eq!(desktop.view, View::Minimal);
    assert_eq!(desktop.input.mode, Mode::Keep);
    assert!(viewport_commands(&output).iter().any(|command| matches!(command, ViewportCommand::InnerSize(size) if (size.x - 640.0).abs() < 0.1)));
    let output = render(&mut desktop, vec![chord(Key::M)]);
    assert_eq!(desktop.view, View::Full);
    assert_eq!(desktop.full_size, egui::vec2(800.0, 600.0));
    assert!(viewport_commands(&output).iter().any(
        |command| matches!(command, ViewportCommand::InnerSize(size) if *size == desktop.full_size)
    ));
    tokio::task::yield_now().await;
    assert!(backend.try_recv().is_err());
}

#[tokio::test]
async fn minimal_fits_two_to_one_video_in_800_by_600_without_chrome() {
    let (ctx, mut desktop, _backend) = setup();
    ctx.tessellation_options_mut(|options| options.feathering = false);
    desktop.toggle_view(&ctx);
    let output = render(&mut desktop, Vec::new());
    assert_eq!(
        desktop.input.rect.unwrap(),
        egui::Rect::from_min_size(egui::pos2(0.0, 100.0), egui::vec2(800.0, 400.0))
    );
    fn has_chrome(shape: &egui::Shape) -> bool {
        match shape {
            egui::Shape::Text(_) => true,
            egui::Shape::Rect(rect) => rect.stroke != egui::Stroke::NONE,
            egui::Shape::Vec(shapes) => shapes.iter().any(has_chrome),
            _ => false,
        }
    }
    assert!(!output.shapes.iter().any(|shape| has_chrome(&shape.shape)));
    let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
    assert!(meshes.iter().any(|shape| matches!(&shape.primitive, egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() && mesh.calc_bounds().intersect(shape.clip_rect) == desktop.input.rect.unwrap())));
}

#[tokio::test]
async fn minimal_letterbox_clicks_and_typing_stay_local() {
    let (ctx, mut desktop, mut backend) = setup();
    desktop.toggle_view(&ctx);
    render(&mut desktop, Vec::new());

    for position in [egui::pos2(400.0, 50.0), egui::pos2(400.0, 550.0)] {
        desktop.input.focused = true;
        render(
            &mut desktop,
            vec![
                Event::PointerMoved(position),
                click(position),
                Event::Text("local".into()),
            ],
        );

        assert!(!desktop.input.focused);
        tokio::task::yield_now().await;
        assert!(backend.try_recv().is_err());
    }
}
