use crate::{
    config::{Backend, Config},
    frame::Frame,
    state::AppState,
};
use anyhow::Context;
use nokhwa::{
    pixel_format::RgbFormat,
    utils::{CameraIndex, RequestedFormat, RequestedFormatType},
    Camera,
};
use std::{sync::Arc, time::Duration};

pub(super) fn authorize_camera() -> anyhow::Result<()> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    nokhwa::nokhwa_initialize(move |granted| {
        if sender.send(granted).is_err() {
            tracing::debug!("camera authorization caller stopped");
        }
    });
    anyhow::ensure!(
        receiver.recv_timeout(Duration::from_secs(30))?,
        "camera access was denied"
    );
    Ok(())
}

pub fn capture(config: &Config, state: &AppState) -> anyhow::Result<()> {
    anyhow::ensure!(
        config.backend == Backend::Hardware && config.allow_hardware,
        "hardware permission required"
    );
    let index = config.camera.context("camera index is required")?;
    authorize_camera()?;
    let format = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera =
        Camera::new(CameraIndex::Index(index), format).context("opening selected camera")?;
    camera.open_stream().context("starting video capture")?;
    let result = read_frames(&mut camera, state);
    state.frames.send_replace(None);
    let stopped = camera.stop_stream().context("stopping video capture");
    result.and(stopped)
}

fn read_frames(camera: &mut Camera, state: &AppState) -> anyhow::Result<()> {
    let mut sequence = 0_u64;
    while !state.shutdown.is_cancelled() {
        let buffer = camera.frame().context("reading video frame")?;
        let decoded = buffer
            .decode_image::<RgbFormat>()
            .context("decoding video frame")?;
        let frame = Frame::from_rgb(
            decoded.width(),
            decoded.height(),
            decoded.into_raw(),
            sequence,
        )?;
        state.frames.send_replace(Some(Arc::new(frame)));
        sequence = sequence.wrapping_add(1);
    }
    Ok(())
}
