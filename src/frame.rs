use anyhow::Context;
use image::{codecs::jpeg::JpegEncoder, ExtendedColorType};
use std::sync::{Arc, OnceLock};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

/// One video frame held as RGBA pixels, a JPEG, or both.
///
/// A frame is built from one representation and derives the other on first
/// use, so pixels nobody displays are never decoded and JPEGs nobody requests
/// are never encoded.
#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub sequence: u64,
    rgba: OnceLock<Result<Vec<u8>, String>>,
    jpeg: OnceLock<Result<Vec<u8>, String>>,
}

impl Frame {
    pub fn from_rgba(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        sequence: u64,
    ) -> anyhow::Result<Self> {
        anyhow::ensure!(
            width > 0
                && height > 0
                && u64::from(width)
                    .checked_mul(u64::from(height))
                    .and_then(|pixels| pixels.checked_mul(4))
                    == Some(u64::try_from(rgba.len())?),
            "invalid RGBA frame length"
        );
        Ok(Self {
            width,
            height,
            sequence,
            rgba: OnceLock::from(Ok(rgba)),
            jpeg: OnceLock::new(),
        })
    }

    /// Wraps a complete JPEG after reading only its header.
    pub fn from_jpeg(jpeg: Vec<u8>, sequence: u64) -> anyhow::Result<Self> {
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(&jpeg[..]), decoder_options());
        decoder
            .decode_headers()
            .map_err(|error| anyhow::anyhow!("reading JPEG header: {error:?}"))?;
        let info = decoder
            .info()
            .context("JPEG header has no image information")?;
        anyhow::ensure!(info.width > 0 && info.height > 0, "JPEG has no pixels");
        Ok(Self {
            width: info.width.into(),
            height: info.height.into(),
            sequence,
            rgba: OnceLock::new(),
            jpeg: OnceLock::from(Ok(jpeg)),
        })
    }

    /// RGBA pixels, decoding the source JPEG on first use.
    pub fn rgba(&self) -> Result<&[u8], String> {
        self.rgba
            .get_or_init(|| decode_rgba(self.jpeg()?, self.width, self.height))
            .as_deref()
            .map_err(Clone::clone)
    }

    /// JPEG bytes, encoding the source pixels on first use.
    pub fn jpeg(&self) -> Result<&[u8], String> {
        self.jpeg
            .get_or_init(|| encode_jpeg(self.rgba()?, self.width, self.height))
            .as_deref()
            .map_err(Clone::clone)
    }
}

/// Tolerant decoding, as the `image` crate does: capture chips emit slightly
/// non-conforming JPEGs that strict mode would reject.
fn decoder_options() -> DecoderOptions {
    DecoderOptions::default().set_strict_mode(false)
}

fn decode_rgba(jpeg: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    // libjpeg-turbo is the fast path. It also fails on recoverable warnings, so
    // fall back to the tolerant decoder rather than drop a usable frame.
    let rgba = match turbojpeg::decompress(jpeg, turbojpeg::PixelFormat::RGBA) {
        Ok(image) => image.pixels,
        Err(error) => {
            tracing::debug!(%error, "libjpeg-turbo rejected frame; using tolerant decoder");
            let options = decoder_options().jpeg_set_out_colorspace(ColorSpace::RGBA);
            JpegDecoder::new_with_options(ZCursor::new(jpeg), options)
                .decode()
                .map_err(|error| format!("decoding JPEG: {error:?}"))?
        }
    };
    let expected = u64::from(width) * u64::from(height) * 4;
    if u64::try_from(rgba.len()).ok() != Some(expected) {
        return Err("decoded JPEG size differs from its header".into());
    }
    Ok(rgba)
}

fn encode_jpeg(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 85)
        .encode(&rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(|error| format!("encoding JPEG: {error}"))?;
    Ok(jpeg)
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
    let mut rgba = Vec::with_capacity(640 * 360 * 4);
    let marker = u32::try_from(sequence % 640)?;
    for y in 0..360_u32 {
        for x in 0..640_u32 {
            let color = if y > 320 && x.abs_diff(marker) < 8 {
                [240, 240, 240]
            } else {
                colors[usize::try_from(x / 80)?]
            };
            rgba.extend_from_slice(&color);
            rgba.push(255);
        }
    }
    Frame::from_rgba(640, 360, rgba, sequence)
}

#[cfg(test)]
mod tests {
    #[test]
    fn impossible_frame_dimensions_are_rejected_without_overflow() {
        assert!(super::Frame::from_rgba(u32::MAX, u32::MAX, vec![], 0).is_err());
        assert!(super::Frame::from_rgba(0, 0, vec![], 0).is_err());
    }

    #[test]
    fn mock_frame_is_decodable_jpeg() {
        let frame = super::test_pattern(7).unwrap();
        let decoded = image::load_from_memory(frame.jpeg().unwrap()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (640, 360));
        assert_eq!(frame.sequence, 7);
    }

    #[test]
    fn jpeg_frame_decodes_pixels_only_on_request() {
        let source = super::Frame::from_rgba(8, 4, [220, 40, 30, 255].repeat(32), 0).unwrap();
        let frame = super::Frame::from_jpeg(source.jpeg().unwrap().to_vec(), 3).unwrap();
        assert_eq!((frame.width, frame.height, frame.sequence), (8, 4, 3));
        assert!(frame.rgba.get().is_none());
        let rgba = frame.rgba().unwrap();
        assert_eq!(rgba.len(), 8 * 4 * 4);
        for pixel in rgba.as_chunks::<4>().0 {
            assert!(pixel[0].abs_diff(220) < 10 && pixel[1].abs_diff(40) < 10);
            assert_eq!(pixel[3], 255);
        }
    }
}
