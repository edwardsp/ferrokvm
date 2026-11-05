use eframe::egui;
use num_traits::ToPrimitive;
use tokio::sync::{mpsc, watch};

use crate::{
    input::{KeyboardRequest, MouseButton, MouseMode, MouseRequest},
    state::AppState,
};

pub enum Command {
    Mouse(MouseRequest),
    Keyboard(KeyboardRequest),
}

pub struct Controls {
    sender: mpsc::Sender<Command>,
    pub errors: watch::Receiver<Option<String>>,
    task: tokio::task::JoinHandle<()>,
}

impl Controls {
    pub fn new(state: AppState, runtime: &tokio::runtime::Handle) -> Self {
        let (sender, mut receiver) = mpsc::channel(128);
        let (errors, error_receiver) = watch::channel(None);
        let task = runtime.spawn(async move {
            loop {
                tokio::select! {
                    () = state.shutdown.cancelled() => break,
                    command = receiver.recv() => {
                        let result = match command {
                            Some(Command::Mouse(request)) => state.mouse(request).await,
                            Some(Command::Keyboard(request)) => state.keyboard(request).await,
                            None => break,
                        };
                        if let Err(error) = result { errors.send_replace(Some(error.to_string())); }
                    }
                }
            }
        });
        Self {
            sender,
            errors: error_receiver,
            task,
        }
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        self.sender
            .try_send(command)
            .map_err(|error| format!("Input queue unavailable: {error}"))
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub fn pointer(rect: egui::Rect, position: egui::Pos2) -> Option<MouseRequest> {
    if !rect.contains(position) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    Some(MouseRequest {
        x: (((position.x - rect.left()) / rect.width()).clamp(0.0, 1.0) * 4095.0)
            .round()
            .to_i32()?,
        y: (((position.y - rect.top()) / rect.height()).clamp(0.0, 1.0) * 4095.0)
            .round()
            .to_i32()?,
        mode: MouseMode::Absolute,
        click: None,
        wheel: 0,
    })
}

pub fn mouse_events(
    events: &[egui::Event],
    rect: egui::Rect,
    hover: Option<egui::Pos2>,
) -> Vec<Command> {
    let mut commands = Vec::new();
    for event in events {
        let request = match event {
            egui::Event::PointerMoved(position) => pointer(rect, *position),
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                ..
            } => pointer(rect, *pos).and_then(|mut request| {
                request.click = Some(match button {
                    egui::PointerButton::Primary => MouseButton::Left,
                    egui::PointerButton::Secondary => MouseButton::Right,
                    egui::PointerButton::Middle => MouseButton::Middle,
                    egui::PointerButton::Extra1 | egui::PointerButton::Extra2 => return None,
                });
                Some(request)
            }),
            egui::Event::MouseWheel { delta, .. } if delta.y.abs() > f32::EPSILON => hover
                .and_then(|position| pointer(rect, position))
                .map(|mut request| {
                    request.wheel = if delta.y > 0.0 { 1 } else { -1 };
                    request
                }),
            _ => None,
        };
        if let Some(request) = request {
            commands.push(Command::Mouse(request));
        }
    }
    commands
}
