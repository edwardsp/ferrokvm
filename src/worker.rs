use crate::{
    error::ControlError,
    protocol::{self, Packet},
    state::{AppState, Command},
};
use std::time::Duration;
use tokio::sync::mpsc;

#[cfg(test)]
mod tests;

pub trait Transport: Send + 'static {
    fn send(&mut self, packet: &Packet) -> Result<(), ControlError>;
}

pub struct MockTransport;

impl Transport for MockTransport {
    fn send(&mut self, _packet: &Packet) -> Result<(), ControlError> {
        Ok(())
    }
}

pub(crate) async fn run<T: Transport>(
    mut transport: T,
    mut commands: mpsc::Receiver<Command>,
    state: AppState,
) -> anyhow::Result<()> {
    let mut failure = None;
    loop {
        let command = tokio::select! {
            biased;
            () = state.shutdown.cancelled() => break,
            command = commands.recv() => match command { Some(command) => command, None => break },
        };
        if command.reply.is_closed() {
            continue;
        }
        let result = tokio::task::spawn_blocking(move || {
            let mut sent = 0_u64;
            let result = send_batch(&mut transport, &command, &mut sent);
            (transport, command.reply, result, sent)
        })
        .await?;
        transport = result.0;
        let (_, reply, outcome, sent) = result;
        let failed = outcome.is_err();
        state.status.send_modify(|status| {
            status.sent_packets = status.sent_packets.saturating_add(sent);
            status.last_error = outcome.as_ref().err().map(ToString::to_string);
            if !failed {
                status.completed_commands = status.completed_commands.saturating_add(1);
            }
        });
        if let Err(error) = &outcome {
            tracing::error!(%error, "input transport failed");
            failure = Some(error.to_string());
        }
        if reply.send(outcome).is_err() {
            tracing::debug!("input caller disconnected after dispatch");
        }
        if failed {
            state.jiggler.send_replace(false);
            state.shutdown.cancel();
            break;
        }
    }
    commands.close();
    while let Ok(command) = commands.try_recv() {
        if command.reply.send(Err(ControlError::Stopped)).is_err() {
            tracing::debug!("queued input caller disconnected");
        }
    }
    tokio::task::spawn_blocking(move || {
        let keyboard = transport.send(&protocol::release_keyboard());
        let mouse = transport.send(&protocol::release_mouse());
        keyboard.and(mouse)
    })
    .await??;
    if let Some(error) = failure {
        anyhow::bail!(error);
    }
    Ok(())
}

fn send_batch<T: Transport>(
    transport: &mut T,
    command: &Command,
    sent: &mut u64,
) -> Result<(), ControlError> {
    for (index, packet) in command.packets.iter().enumerate() {
        if index != 0 && command.pause != Duration::ZERO {
            std::thread::sleep(command.pause);
        }
        transport.send(packet)?;
        *sent = sent.saturating_add(1);
    }
    Ok(())
}
