use std::sync::{Arc, Mutex};

use eframe::{egui, App};
use tokio::{runtime::Handle, sync::mpsc, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use super::{theme, Desktop};
use crate::{config::Config, service::Service, state::AppState};

type Tasks = Arc<Mutex<Vec<JoinHandle<()>>>>;

pub fn run_launcher(config: Config, runtime: Handle) -> anyhow::Result<()> {
    let stop = CancellationToken::new();
    let tasks = Tasks::default();
    let app = Launcher::new(config, runtime.clone(), stop.clone(), Arc::clone(&tasks));
    let result = eframe::run_native(
        "ferrokvm",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("ferrokvm - Connect")
                .with_inner_size(theme::WINDOW)
                .with_min_inner_size(theme::MIN_WINDOW),
            renderer: eframe::Renderer::Glow,
            ..Default::default()
        },
        Box::new(move |creation| {
            theme::apply(&creation.egui_ctx);
            Ok(Box::new(app))
        }),
    );
    stop.cancel();
    let owned = std::mem::take(
        &mut *tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    runtime.block_on(async {
        for task in owned {
            task.await?;
        }
        Ok::<_, anyhow::Error>(())
    })?;
    result.map_err(|error| anyhow::anyhow!("Desktop could not run: {error}. Use --server-only with an explicit backend without a graphical session."))
}

pub(super) enum Message {
    Started(AppState),
    Finished(Result<(), String>),
    #[cfg(feature = "hardware")]
    Devices(Result<crate::hardware::ConnectionDevices, String>),
    #[cfg(feature = "hardware")]
    Modes(
        super::mode_selection::ModeQuery,
        Result<crate::hardware::VideoModes, String>,
    ),
}

pub(super) struct Launcher {
    pub config: Config,
    pub runtime: Handle,
    pub stop: CancellationToken,
    tasks: Tasks,
    pub sender: mpsc::Sender<Message>,
    receiver: mpsc::Receiver<Message>,
    pub desktop: Option<Desktop>,
    pub busy: bool,
    pub refreshing: bool,
    pub error: Option<String>,
    #[cfg(any(feature = "hardware", test))]
    pub serial: Option<String>,
    #[cfg(any(feature = "hardware", test))]
    pub video: Option<u32>,
    #[cfg(feature = "hardware")]
    pub devices: crate::hardware::ConnectionDevices,
    #[cfg(feature = "hardware")]
    pub modes: super::mode_selection::ModeSelection,
}

impl Launcher {
    pub fn track(&self, task: JoinHandle<()>) {
        self.tasks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(task);
    }

    pub fn new(config: Config, runtime: Handle, stop: CancellationToken, tasks: Tasks) -> Self {
        let (sender, receiver) = mpsc::channel(16);
        Self {
            config,
            runtime,
            stop,
            tasks,
            sender,
            receiver,
            desktop: None,
            busy: false,
            refreshing: false,
            error: None,
            #[cfg(any(feature = "hardware", test))]
            serial: None,
            #[cfg(any(feature = "hardware", test))]
            video: None,
            #[cfg(feature = "hardware")]
            devices: Default::default(),
            #[cfg(feature = "hardware")]
            modes: Default::default(),
        }
    }

    pub fn start(&mut self, config: Config, ctx: &egui::Context) {
        self.busy = true;
        self.error = None;
        let sender = self.sender.clone();
        let stop = self.stop.clone();
        let ctx = ctx.clone();
        let task = self.runtime.spawn(async move {
            let result = async {
                let service = Service::start(config).await?;
                let state = service.state.clone();
                let _sent = sender.send(Message::Started(state.clone())).await;
                ctx.request_repaint();
                let wait = service.wait();
                tokio::pin!(wait);
                tokio::select! {
                    result = &mut wait => result,
                    () = stop.cancelled() => {
                        state.shutdown.cancel();
                        wait.await
                    }
                }
            }
            .await;
            let _sent = sender
                .send(Message::Finished(
                    result.map_err(|error: anyhow::Error| format!("{error:#}")),
                ))
                .await;
            ctx.request_repaint();
        });
        self.track(task);
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                Message::Started(state) => {
                    self.desktop = Some(
                        Desktop::with_shutdown_policy(
                            state,
                            self.runtime.clone(),
                            ctx.clone(),
                            false,
                        )
                        .with_remote_port(self.config.port),
                    );
                }
                Message::Finished(result) => {
                    self.desktop = None;
                    self.busy = false;
                    self.error = Some(match result {
                        Ok(()) => "Connection stopped. Choose devices to reconnect.".into(),
                        Err(error) => error,
                    });
                }
                #[cfg(feature = "hardware")]
                Message::Devices(result) => {
                    self.refreshing = false;
                    match result {
                        Ok(devices) => self.accept_devices(devices),
                        Err(error) => self.error = Some(error),
                    }
                }
                #[cfg(feature = "hardware")]
                Message::Modes(query, result) => self.modes.complete(query, result),
            }
        }
    }
}

impl App for Launcher {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if let Some(desktop) = &mut self.desktop {
            desktop.raw_input_hook(ctx, input);
        }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll(ctx);
        match &mut self.desktop {
            Some(desktop) => desktop.update(ctx, frame),
            None => self.draw(ctx),
        }
    }
}

impl Drop for Launcher {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
