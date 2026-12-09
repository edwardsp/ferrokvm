use std::sync::Arc;

use anyhow::Context;
use nokhwa::{utils::FrameFormat, Buffer, Camera};
use tokio::sync::watch;

use crate::state::AppState;

pub(super) fn run(camera: &mut Camera, state: &AppState) -> anyhow::Result<()> {
    let (sender, receiver) = watch::channel(None);
    let runtime = tokio::runtime::Handle::current();
    std::thread::scope(|scope| {
        let decoder = scope.spawn(|| {
            let result = decode_latest(receiver, state, &runtime);
            if result.is_err() {
                state.shutdown.cancel();
            }
            result
        });
        let capture_result = pump(camera, state, sender);
        let decode_result = decoder
            .join()
            .map_err(|_| anyhow::anyhow!("video decoder thread panicked"))?;
        capture_result.and(decode_result)
    })
}

fn pump(
    camera: &mut Camera,
    state: &AppState,
    sender: watch::Sender<Option<Buffer>>,
) -> anyhow::Result<()> {
    let format = camera.camera_format();
    while !state.shutdown.is_cancelled() {
        let raw = camera.frame_raw().context("reading video frame")?;
        // V4L2 hands back the whole capture buffer; copy only the JPEG inside it.
        let payload = match format.format() {
            FrameFormat::MJPEG => &raw[..super::jpeg_end(&raw).unwrap_or(raw.len())],
            _ => &raw[..],
        };
        let buffer = Buffer::new(format.resolution(), payload, format.format());
        sender.send_replace(Some(buffer));
    }
    Ok(())
}

fn decode_latest(
    mut receiver: watch::Receiver<Option<Buffer>>,
    state: &AppState,
    runtime: &tokio::runtime::Handle,
) -> anyhow::Result<()> {
    let mut sequence = 0_u64;
    let mut invalid_frames = 0_u32;
    loop {
        let changed = runtime.block_on(async {
            tokio::select! {
                biased;
                () = state.shutdown.cancelled() => false,
                result = receiver.changed() => result.is_ok(),
            }
        });
        if !changed {
            return Ok(());
        }
        let Some(buffer) = receiver.borrow_and_update().clone() else {
            continue;
        };
        let frame = match super::decode_frame(&buffer, sequence, *state.display.borrow()) {
            Ok(frame) => frame,
            Err(error) => {
                invalid_frames += 1;
                state.frames.send_replace(None);
                if invalid_frames == 1 {
                    tracing::warn!(%error, "discarding malformed video frame; waiting for a complete frame");
                }
                if invalid_frames >= 120 {
                    return Err(error.context("120 consecutive video frames could not be decoded"));
                }
                continue;
            }
        };
        invalid_frames = 0;
        state.frames.send_replace(Some(Arc::new(frame)));
        sequence = sequence.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nokhwa::utils::{FrameFormat, Resolution};

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn decoder_consumes_latest_frame_not_queued_history() {
        let (sender, receiver) = watch::channel(None);
        let (state, _commands) = AppState::new("mock");
        for value in 0..100_u8 {
            sender.send_replace(Some(Buffer::new(
                Resolution::new(1, 1),
                &[value, 0, 0],
                FrameFormat::RAWRGB,
            )));
        }
        let mut frames = state.frames.subscribe();
        let runtime = tokio::runtime::Handle::current();
        let worker_state = state.clone();
        let task =
            tokio::task::spawn_blocking(move || decode_latest(receiver, &worker_state, &runtime));
        frames.changed().await.unwrap();
        assert_eq!(
            frames.borrow().as_ref().unwrap().rgba().unwrap(),
            [99, 0, 0, 255]
        );
        state.shutdown.cancel();
        task.await.unwrap().unwrap();
    }
}
