use image::{codecs::jpeg::JpegEncoder, ExtendedColorType};
use std::sync::Arc;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
    pub jpeg: Vec<u8>,
    pub sequence: u64,
}

impl Frame {
    pub fn from_rgb(width: u32, height: u32, rgb: Vec<u8>, sequence: u64) -> anyhow::Result<Self> {
        anyhow::ensure!(
            width > 0
                && height > 0
                && u64::from(width)
                    .checked_mul(u64::from(height))
                    .and_then(|pixels| pixels.checked_mul(3))
                    == Some(u64::try_from(rgb.len())?),
            "invalid RGB frame length"
        );
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 85).encode(
            &rgb,
            width,
            height,
            ExtendedColorType::Rgb8,
        )?;
        Ok(Self {
            width,
            height,
            rgb,
            jpeg,
            sequence,
        })
    }
}

pub async fn mock_frames(
    frames: watch::Sender<Option<Arc<Frame>>>,
    stop: CancellationToken,
) -> anyhow::Result<()> {
    let mut timer = tokio::time::interval(std::time::Duration::from_millis(200));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut sequence = 0_u64;
    loop {
        tokio::select! {
            biased;
            () = stop.cancelled() => return Ok(()),
            _ = timer.tick() => {
                let frame = tokio::task::spawn_blocking(move || test_pattern(sequence)).await??;
                frames.send_replace(Some(Arc::new(frame)));
                sequence = sequence.wrapping_add(1);
            }
        }
    }
}

fn test_pattern(sequence: u64) -> anyhow::Result<Frame> {
    let colors = [
        [190, 190, 190],
        [180, 180, 30],
        [30, 180, 180],
        [30, 180, 40],
        [180, 30, 180],
        [180, 40, 30],
        [30, 40, 180],
        [25, 25, 25],
    ];
    let mut rgb = Vec::with_capacity(640 * 360 * 3);
    let marker = u32::try_from(sequence % 640)?;
    for y in 0..360_u32 {
        for x in 0..640_u32 {
            let color = if y > 320 && x.abs_diff(marker) < 8 {
                [240, 240, 240]
            } else {
                colors[usize::try_from(x / 80)?]
            };
            rgb.extend_from_slice(&color);
        }
    }
    Frame::from_rgb(640, 360, rgb, sequence)
}

#[cfg(test)]
mod tests {
    #[test]
    fn impossible_frame_dimensions_are_rejected_without_overflow() {
        assert!(super::Frame::from_rgb(u32::MAX, u32::MAX, vec![], 0).is_err());
        assert!(super::Frame::from_rgb(0, 0, vec![], 0).is_err());
    }

    #[test]
    fn mock_frame_is_decodable_jpeg() {
        let frame = super::test_pattern(7).unwrap();
        let decoded = image::load_from_memory(&frame.jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (640, 360));
        assert_eq!(frame.sequence, 7);
    }
}
