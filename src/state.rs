use crate::{
    error::ControlError,
    frame::Frame,
    input::{KeyboardRequest, MouseRequest, PointerReport},
    protocol::{self, Packet},
};
use std::{sync::Arc, time::Duration};
use tokio::sync::{mpsc, oneshot, watch};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
pub struct AppState {
    pub frames: watch::Sender<Option<Arc<Frame>>>,
    /// True while a viewer shows video; capture decodes pixels only then.
    pub display: watch::Sender<bool>,
    pub jiggler: watch::Sender<bool>,
    pub shutdown: CancellationToken,
    pub backend: &'static str,
    pub status: watch::Sender<ControllerStatus>,
    commands: mpsc::Sender<Command>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn saturated_queue_returns_busy_without_waiting() {
        let (state, _receiver) = AppState::new("mock");
        for _ in 0..32 {
            let (reply, _response) = oneshot::channel();
            state
                .commands
                .try_send(Command {
                    packets: vec![],
                    pause: Duration::ZERO,
                    jiggler: false,
                    reply,
                })
                .unwrap();
        }
        assert!(matches!(
            state.keyboard(KeyboardRequest::default()).await,
            Err(ControlError::Busy)
        ));
    }

    #[tokio::test]
    async fn shutdown_rejects_new_commands() {
        let (state, _receiver) = AppState::new("mock");
        state.shutdown.cancel();
        assert!(matches!(
            state.keyboard(KeyboardRequest::default()).await,
            Err(ControlError::Stopped)
        ));
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct ControllerStatus {
    pub completed_commands: u64,
    pub sent_packets: u64,
    pub last_error: Option<String>,
    pub mouse_buttons: u8,
}

pub(crate) struct Command {
    pub packets: Vec<Packet>,
    pub pause: Duration,
    pub jiggler: bool,
    pub reply: oneshot::Sender<Result<(), ControlError>>,
}

impl AppState {
    pub(crate) fn new(backend: &'static str) -> (Self, mpsc::Receiver<Command>) {
        let (commands, receiver) = mpsc::channel(32);
        (
            Self {
                frames: watch::channel(None).0,
                display: watch::channel(false).0,
                jiggler: watch::channel(false).0,
                shutdown: CancellationToken::new(),
                backend,
                status: watch::channel(ControllerStatus::default()).0,
                commands,
            },
            receiver,
        )
    }

    pub async fn mouse(&self, request: MouseRequest) -> Result<(), ControlError> {
        self.dispatch(protocol::mouse(&request)?, Duration::from_millis(5))
            .await
    }

    pub async fn keyboard(&self, request: KeyboardRequest) -> Result<(), ControlError> {
        self.dispatch(protocol::keyboard(&request)?, Duration::from_millis(5))
            .await
    }

    pub async fn pointer_report(&self, report: PointerReport) -> Result<(), ControlError> {
        self.dispatch(vec![protocol::pointer_report(report)?], Duration::ZERO)
            .await
    }

    pub(crate) async fn jiggle(&self, packets: Vec<Packet>) -> Result<(), ControlError> {
        self.enqueue(CommandSpec {
            packets,
            pause: Duration::from_millis(100),
            jiggler: true,
        })
        .await
    }

    pub(crate) async fn dispatch(
        &self,
        packets: Vec<Packet>,
        pause: Duration,
    ) -> Result<(), ControlError> {
        self.enqueue(CommandSpec {
            packets,
            pause,
            jiggler: false,
        })
        .await
    }

    async fn enqueue(&self, spec: CommandSpec) -> Result<(), ControlError> {
        if self.shutdown.is_cancelled() {
            return Err(ControlError::Stopped);
        }
        let (reply, response) = oneshot::channel();
        self.commands
            .try_send(Command {
                packets: spec.packets,
                pause: spec.pause,
                jiggler: spec.jiggler,
                reply,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => ControlError::Busy,
                mpsc::error::TrySendError::Closed(_) => ControlError::Stopped,
            })?;
        response.await.map_err(|_| ControlError::Stopped)?
    }
}

struct CommandSpec {
    packets: Vec<Packet>,
    pause: Duration,
    jiggler: bool,
}
