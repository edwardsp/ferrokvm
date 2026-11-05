use crate::{
    input::{MouseMode, MouseRequest},
    protocol,
    state::AppState,
};
use std::time::Duration;
use tokio::time::{Instant, MissedTickBehavior};

pub async fn run(state: AppState, period: Duration) -> anyhow::Result<()> {
    anyhow::ensure!(!period.is_zero(), "jiggler interval must be positive");
    let mut enabled = state.jiggler.subscribe();
    loop {
        if !*enabled.borrow_and_update() {
            tokio::select! {
                () = state.shutdown.cancelled() => return Ok(()),
                result = enabled.changed() => { result?; continue; }
            }
        }
        let mut timer = tokio::time::interval_at(Instant::now() + period, period);
        timer.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                biased;
                () = state.shutdown.cancelled() => return Ok(()),
                result = enabled.changed() => { result?; break; },
                _ = timer.tick() => {
                    let request = MouseRequest { x: 1, y: 0, mode: MouseMode::Relative, click: None, wheel: 0 };
                    let mut packets = protocol::mouse(&request)?;
                    packets.extend(protocol::mouse(&MouseRequest { x: -1, ..request })?);
                    if let Err(error) = state.dispatch(packets, Duration::from_millis(100)).await {
                        tracing::warn!(%error, "keep-awake stopped");
                        state.jiggler.send_replace(false);
                        break;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn waits_full_interval_and_sends_balanced_pair() {
        let (state, mut commands) = AppState::new("mock");
        state.jiggler.send_replace(true);
        let task = tokio::spawn(run(state.clone(), Duration::from_secs(30)));
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(29)).await;
        assert!(commands.try_recv().is_err());
        tokio::time::advance(Duration::from_secs(1)).await;
        let command = commands.recv().await.unwrap();
        assert_eq!(command.packets[0].bytes()[7], 1);
        assert_eq!(command.packets[1].bytes()[7], 255);
        assert_eq!(command.pause, Duration::from_millis(100));
        command.reply.send(Ok(())).unwrap();
        state.jiggler.send_replace(false);
        tokio::task::yield_now().await;
        tokio::time::advance(Duration::from_secs(60)).await;
        assert!(commands.try_recv().is_err());
        state.shutdown.cancel();
        task.await.unwrap().unwrap();
    }
}
