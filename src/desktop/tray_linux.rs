use std::time::Duration;

use ksni::TrayMethods;
use tokio::sync::watch;

use super::{
    super::{theme, window::Window},
    Status,
};
use crate::state::AppState;

pub struct Tray {
    status: watch::Receiver<Status>,
    _task: tokio::task::JoinHandle<()>,
    stop: tokio_util::sync::CancellationToken,
}

impl Tray {
    pub fn new(state: AppState, runtime: &tokio::runtime::Handle, window: Window) -> Self {
        let (sender, status) = watch::channel(Status::Starting);
        let stop = state.shutdown.child_token();
        let task_stop = stop.clone();
        let task = runtime.spawn(async move {
            let item = Item {
                state: state.clone(),
                window: window.clone(),
                status: sender.clone(),
            };
            let registration = tokio::time::timeout(Duration::from_secs(5), item.spawn())
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let handle = match registration {
                Ok(handle) => handle,
                Err(error) => {
                    sender.send_replace(Status::Failed(format!(
                        "Tray unavailable: {error}. Window remains accessible."
                    )));
                    window.show(true);
                    return;
                }
            };
            sender.send_replace(Status::Ready);
            window.ctx.request_repaint();
            let mut jiggler = state.jiggler.subscribe();
            loop {
                tokio::select! {
                    () = task_stop.cancelled() => break,
                    changed = jiggler.changed() => {
                        if changed.is_err() || handle.update(|_| ()).await.is_none() { break; }
                    }
                }
            }
            handle.shutdown().await;
        });
        Self {
            status,
            _task: task,
            stop,
        }
    }

    pub fn status(&self) -> Status {
        self.status.borrow().clone()
    }

    pub fn refresh(&self) {}
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

struct Item {
    state: AppState,
    window: Window,
    status: watch::Sender<Status>,
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "ferrokvm".into()
    }
    fn title(&self) -> String {
        "ferrokvm".into()
    }

    fn activate(&mut self, _: i32, _: i32) {
        self.window.toggle();
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let rgba = theme::icon_rgba();
        let mut argb = Vec::with_capacity(rgba.len());
        for pixel in rgba.chunks_exact(4) {
            if let [red, green, blue, alpha] = pixel {
                argb.extend_from_slice(&[*alpha, *red, *green, *blue]);
            }
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data: argb,
        }]
    }

    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        self.status.send_replace(Status::Failed(format!(
            "Tray disconnected: {reason:?}. Window restored."
        )));
        self.window.show(true);
        false
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        vec![
            ksni::menu::StandardItem {
                label: "Show / Hide Window".into(),
                activate: Box::new(|item: &mut Self| item.window.toggle()),
                ..Default::default()
            }
            .into(),
            ksni::menu::CheckmarkItem {
                label: "Keep awake".into(),
                checked: *self.state.jiggler.borrow(),
                activate: Box::new(|item: &mut Self| {
                    item.state
                        .jiggler
                        .send_modify(|enabled| *enabled = !*enabled);
                    item.window.ctx.request_repaint();
                }),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            ksni::menu::StandardItem {
                label: "Quit".into(),
                activate: Box::new(|item: &mut Self| item.window.quit(&item.state)),
                ..Default::default()
            }
            .into(),
        ]
    }
}
