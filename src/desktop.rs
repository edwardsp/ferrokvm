use std::time::Duration;

use eframe::egui;

use crate::state::AppState;

mod chrome;
mod controls;
#[cfg(test)]
mod drag_tests;
mod interaction;
mod keyboard;
mod launcher;
#[cfg(feature = "hardware")]
mod launcher_devices_ui;
#[cfg(test)]
mod launcher_layout_tests;
#[cfg(all(test, feature = "hardware"))]
mod launcher_mode_tests;
#[cfg(feature = "hardware")]
mod launcher_modes;
mod launcher_readiness;
#[cfg(all(test, feature = "hardware"))]
mod launcher_readiness_tests;
#[cfg(test)]
mod launcher_tests;
mod launcher_ui;
#[cfg(test)]
mod launcher_ui_tests;
#[cfg(feature = "hardware")]
mod mode_selection;
#[cfg(feature = "hardware")]
mod mode_ui;
pub use launcher::run_launcher;
mod layout_tests;
mod lifecycle;
#[cfg(test)]
mod lifecycle_tests;
mod pointer;
mod queue;
#[cfg(test)]
mod queue_tests;
#[cfg(test)]
mod shortcut_tests;
mod theme;
mod viewer;
mod visibility;
mod window;

#[cfg(test)]
mod interaction_tests;
#[cfg(test)]
mod release_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_tests;

pub fn run(
    state: AppState,
    runtime: tokio::runtime::Handle,
    remote_port: u16,
) -> anyhow::Result<()> {
    let shutdown = state.shutdown.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ferrokvm")
            .with_inner_size(theme::WINDOW)
            .with_min_inner_size(theme::MIN_WINDOW),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let result = eframe::run_native(
        "ferrokvm",
        options,
        Box::new(move |creation| {
            Ok(Box::new(
                Desktop::new(state, runtime, creation.egui_ctx.clone())
                    .with_remote_port(remote_port),
            ))
        }),
    );
    shutdown.cancel();
    result.map_err(|error| anyhow::anyhow!("Desktop could not run: {error}. Use --server-only on systems without a graphical session."))
}

struct Desktop {
    state: AppState,
    window: window::Window,
    controls: controls::Controls,
    viewer: viewer::Viewer,
    input: interaction::Input,
    view: interaction::View,
    full_size: egui::Vec2,
    error: Option<String>,
    wake_task: tokio::task::JoinHandle<()>,
    close_on_shutdown: bool,
    runtime: tokio::runtime::Handle,
    remote_port: u16,
    remote: Option<crate::remote::RemoteControl>,
    visibility: visibility::Visibility,
    mapped: bool,
}

impl Desktop {
    fn new(state: AppState, runtime: tokio::runtime::Handle, ctx: egui::Context) -> Self {
        Self::with_shutdown_policy(state, runtime, ctx, true)
    }

    fn with_shutdown_policy(
        state: AppState,
        runtime: tokio::runtime::Handle,
        ctx: egui::Context,
        close_on_shutdown: bool,
    ) -> Self {
        theme::apply(&ctx);
        let controls = controls::Controls::new(state.clone(), &runtime);
        let mut window = window::Window::new(ctx.clone());
        window.queue = Some(std::sync::Arc::clone(&controls.queue));
        let input = interaction::Input {
            queue: Some(std::sync::Arc::clone(&controls.queue)),
            ..Default::default()
        };
        let mut frames = state.frames.subscribe();
        let display = state.display.subscribe();
        let shutdown = state.shutdown.clone();
        let wake_task = runtime.spawn(async move {
            let mut heartbeat = tokio::time::interval(Duration::from_millis(250));
            loop {
                tokio::select! {
                    () = shutdown.cancelled() => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(egui::CursorGrab::None));
                        if close_on_shutdown {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ctx.request_repaint();
                        break;
                    }
                    changed = frames.changed() => {
                        if changed.is_err() { break; }
                        // While hidden, the heartbeat alone notices the window returning.
                        if *display.borrow() {
                            ctx.request_repaint();
                        }
                    }
                    _ = heartbeat.tick() => ctx.request_repaint(),
                }
            }
        });
        Self {
            state,
            window,
            controls,
            viewer: viewer::Viewer::default(),
            input,
            view: interaction::View::Full,
            full_size: theme::WINDOW.into(),
            error: None,
            wake_task,
            close_on_shutdown,
            runtime,
            remote_port: crate::config::DEFAULT_REMOTE_PORT,
            remote: None,
            visibility: visibility::Visibility::default(),
            mapped: true,
        }
    }

    fn with_remote_port(mut self, port: u16) -> Self {
        self.remote_port = port;
        self
    }

    fn toggle_remote(&mut self) {
        if self.remote.take().is_some() {
            return;
        }
        match crate::remote::RemoteControl::open(&self.runtime, &self.state, self.remote_port) {
            Ok(remote) => self.remote = Some(remote),
            Err(error) => self.error = Some(format!("Remote control: {error:#}")),
        }
    }

    fn send(&mut self, command: controls::Command) -> bool {
        if let Err(error) = self.controls.send(command) {
            self.error = Some(error);
            self.input.release(&self.window.ctx);
            return false;
        }
        true
    }

    fn draw(&mut self, ctx: &egui::Context) {
        let view = match self.view {
            interaction::View::Full => "Full",
            interaction::View::Minimal => "Minimal",
        };
        let mode = match self.input.mode {
            interaction::Mode::Normal => "normal input",
            interaction::Mode::Keep => "retention on",
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "ferrokvm - {view} - {mode} (Ctrl+Alt+L)"
        )));
        if self.view == interaction::View::Full {
            self.toolbar(ctx);
        }
        let frame = self.state.frames.borrow().clone();
        let mut image_rect = None;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(theme::CANVAS)
                    .inner_margin(match self.view {
                        interaction::View::Full => theme::INSET,
                        interaction::View::Minimal => 0,
                    }),
            )
            .show(ctx, |ui| {
                match self.viewer.show_view(ui, frame.as_deref(), self.view) {
                    Ok(rect) => image_rect = rect,
                    Err(error) => {
                        self.error = Some(error);
                        self.input.release(ctx);
                    }
                }
            });
        if self.state.shutdown.is_cancelled() {
            self.input.release(ctx);
            return;
        }
        for command in self.input.forward(ctx, image_rect) {
            if !self.send(command) {
                break;
            }
        }
    }
}

impl eframe::App for Desktop {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.input.prepare(ctx, input) {
            self.toggle_view(ctx);
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.mapped = self.visibility.mapped(frame);
        self.lifecycle(ctx);
        if self.controls.errors.has_changed().unwrap_or(false) {
            self.error = self.controls.errors.borrow_and_update().clone();
            self.input.release(ctx);
        }
        if let Some(failure) = self.remote.as_ref().and_then(|remote| remote.failure()) {
            self.remote = None;
            self.error = Some(failure);
        }
        // Nothing is visible while minimised or unmapped; skip uploading frames nobody sees.
        if *self.state.display.borrow() {
            self.draw(ctx);
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.input.release(&self.window.ctx);
        self.state.shutdown.cancel();
        self.wake_task.abort();
    }
}
