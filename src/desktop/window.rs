use std::sync::Arc;

use eframe::egui::{Context, ViewportCommand};

pub struct Window {
    pub ctx: Context,
    pub queue: Option<Arc<super::queue::Queue>>,
}

impl Window {
    pub fn new(ctx: Context) -> Self {
        Self { ctx, queue: None }
    }

    pub fn quit(&self, state: &crate::state::AppState) {
        if let Some(queue) = &self.queue {
            queue.reset();
        }
        self.ctx
            .send_viewport_cmd(ViewportCommand::CursorGrab(eframe::egui::CursorGrab::None));
        state.shutdown.cancel();
        self.ctx.send_viewport_cmd(ViewportCommand::Close);
        self.ctx.request_repaint();
    }
}
