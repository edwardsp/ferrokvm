use crate::{
    config::{Backend, Config},
    frame::Frame,
    state::AppState,
};
use anyhow::Context;
use nokhwa::{
    pixel_format::RgbFormat,
    utils::{CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType},
    Buffer, Camera,
};
use std::time::Duration;

mod pipeline;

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
    let advertised = super::list_video_modes(index)?;
    let mode = select_mode(&advertised.modes, config)?;
    let format =
        RequestedFormat::new::<RgbFormat>(RequestedFormatType::Exact(mode.camera_format()));
    let mut camera = Camera::new(CameraIndex::Index(index), format)
        .context("opening selected camera with requested capture mode")?;
    anyhow::ensure!(
        camera.camera_format() == mode.camera_format(),
        "camera did not accept requested capture mode: {}",
        camera.camera_format()
    );
    tracing::info!(format = %camera.camera_format(), "video format negotiated");
    camera.open_stream().context("starting video capture")?;
    let result = pipeline::run(&mut camera, state);
    state.frames.send_replace(None);
    let stopped = camera.stop_stream().context("stopping video capture");
    result.and(stopped)
}

fn select_mode(modes: &[super::VideoMode], config: &Config) -> anyhow::Result<super::VideoMode> {
    modes.iter().copied().filter(|mode| {
        mode.width == config.width && mode.height == config.height
            && mode.format == config.video_format && config.fps.is_none_or(|fps| mode.fps == fps)
    }).max_by_key(|mode| mode.fps).with_context(|| format!(
        "camera does not advertise {}x{} {:?} at {}; use the connection screen to load supported modes",
        config.width, config.height, config.video_format,
        config.fps.map_or_else(|| "any FPS".into(), |fps| format!("{fps} FPS"))))
}

fn decode_frame(buffer: &Buffer, sequence: u64) -> anyhow::Result<Frame> {
    let decoded = match buffer.source_frame_format() {
        FrameFormat::MJPEG => {
            let decoded =
                image::load_from_memory_with_format(buffer.buffer(), image::ImageFormat::Jpeg)
                    .context("decoding MJPEG capture payload")?
                    .into_rgb8();
            anyhow::ensure!(
                (decoded.width(), decoded.height())
                    == (buffer.resolution().width(), buffer.resolution().height()),
                "MJPEG frame dimensions differ from the negotiated capture mode"
            );
            let end = buffer
                .buffer()
                .windows(2)
                .position(|bytes| bytes == [0xff, 0xd9])
                .context("MJPEG frame has no end marker")?
                + 2;
            return Ok(Frame {
                width: decoded.width(),
                height: decoded.height(),
                rgb: decoded.into_raw(),
                jpeg: buffer.buffer()[..end].to_vec(),
                sequence,
            });
        }
        _ => buffer
            .decode_image::<RgbFormat>()
            .context("decoding raw capture payload")?,
    };
    Frame::from_rgb(
        decoded.width(),
        decoded.height(),
        decoded.into_raw(),
        sequence,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nokhwa::{
        utils::{FrameFormat, Resolution},
        Buffer,
    };

    #[test]
    fn capture_keeps_1080p_even_when_lower_resolution_is_faster() {
        use crate::{config::PixelFormat, hardware::VideoMode};
        use clap::Parser;
        let formats = [
            VideoMode {
                width: 1360,
                height: 768,
                fps: 60,
                format: PixelFormat::Mjpeg,
            },
            VideoMode {
                width: 1920,
                height: 1080,
                fps: 30,
                format: PixelFormat::Mjpeg,
            },
            VideoMode {
                width: 1920,
                height: 1080,
                fps: 15,
                format: PixelFormat::Mjpeg,
            },
        ];
        let selected = select_mode(&formats, &Config::parse_from(["ferrokvm"])).unwrap();
        assert_eq!((selected.width, selected.height), (1920, 1080));
        assert_eq!(selected.fps, 30);
    }

    #[test]
    fn capture_rejects_devices_without_1080p() {
        use clap::Parser;
        let formats = [crate::hardware::VideoMode {
            width: 1360,
            height: 768,
            fps: 60,
            format: crate::config::PixelFormat::Mjpeg,
        }];
        assert!(select_mode(&formats, &Config::parse_from(["ferrokvm"])).is_err());
    }

    #[test]
    fn explicit_fps_and_format_are_not_silently_substituted() {
        use crate::{config::PixelFormat, hardware::VideoMode};
        use clap::Parser;
        let formats = [
            VideoMode {
                width: 1920,
                height: 1080,
                fps: 30,
                format: PixelFormat::Mjpeg,
            },
            VideoMode {
                width: 1920,
                height: 1080,
                fps: 15,
                format: PixelFormat::Yuyv,
            },
        ];
        assert!(select_mode(&formats, &Config::parse_from(["ferrokvm", "--fps", "60"])).is_err());
        let selected = select_mode(
            &formats,
            &Config::parse_from(["ferrokvm", "--fps", "15", "--video-format", "yuyv"]),
        )
        .unwrap();
        assert_eq!(selected, formats[1]);
    }

    #[test]
    fn native_capture_decoder_accepts_mjpeg_frames() {
        let frame = Frame::from_rgb(8, 8, [220, 40, 30].repeat(64), 0).unwrap();
        let buffer = Buffer::new(Resolution::new(8, 8), &frame.jpeg, FrameFormat::MJPEG);

        let decoded = decode_frame(&buffer, 0).unwrap();

        assert_eq!((decoded.width, decoded.height), (8, 8));
        for pixel in decoded.rgb.chunks_exact(3) {
            assert!(pixel[0].abs_diff(220) < 10);
            assert!(pixel[1].abs_diff(40) < 10);
            assert!(pixel[2].abs_diff(30) < 10);
        }
    }

    #[test]
    fn malformed_mjpeg_returns_error_instead_of_panicking() {
        let buffer = Buffer::new(
            Resolution::new(8, 8),
            &[0x05, 0x14, 0, 0],
            FrameFormat::MJPEG,
        );
        assert!(decode_frame(&buffer, 0).is_err());
    }

    #[test]
    fn jpeg_cannot_silently_report_a_smaller_capture_than_negotiated() {
        let frame = Frame::from_rgb(8, 8, [220, 40, 30].repeat(64), 0).unwrap();
        let buffer = Buffer::new(Resolution::new(1920, 1080), &frame.jpeg, FrameFormat::MJPEG);
        assert!(decode_frame(&buffer, 0).is_err());
    }

    #[test]
    fn mjpeg_preserves_original_jpeg_without_capture_buffer_padding() {
        let frame = Frame::from_rgb(8, 8, [220, 40, 30].repeat(64), 0).unwrap();
        let mut padded = frame.jpeg.clone();
        padded.extend_from_slice(&[0; 1024]);
        let buffer = Buffer::new(Resolution::new(8, 8), &padded, FrameFormat::MJPEG);
        let decoded = decode_frame(&buffer, 42).unwrap();
        assert_eq!(decoded.jpeg, frame.jpeg);
        assert_eq!(decoded.sequence, 42);
    }

    #[test]
    #[ignore = "manual hardware-free capture processing benchmark"]
    fn benchmark_mjpeg_processing() {
        let rgb: Vec<u8> = (0..1360_u32 * 768)
            .flat_map(|index| {
                [
                    u8::try_from(index % 251).unwrap(),
                    u8::try_from(index / 1360 % 251).unwrap(),
                    90,
                ]
            })
            .collect();
        let frame = Frame::from_rgb(1360, 768, rgb, 0).unwrap();
        let buffer = Buffer::new(Resolution::new(1360, 768), &frame.jpeg, FrameFormat::MJPEG);
        let start = std::time::Instant::now();
        for sequence in 0..10 {
            std::hint::black_box(decode_frame(&buffer, sequence).unwrap());
        }
        println!(
            "1360x768 MJPEG processing: {:.2} ms/frame",
            start.elapsed().as_secs_f64() * 100.0
        );
    }

    #[test]
    fn valid_mjpeg_decodes_after_incomplete_startup_frame() {
        let bad = Buffer::new(
            Resolution::new(8, 8),
            &[0x28, 0xa0, 0x02, 0x8a],
            FrameFormat::MJPEG,
        );
        let frame = Frame::from_rgb(8, 8, [220, 40, 30].repeat(64), 0).unwrap();
        let good = Buffer::new(Resolution::new(8, 8), &frame.jpeg, FrameFormat::MJPEG);
        let decoded: Vec<_> = [bad, good]
            .iter()
            .filter_map(|buffer| decode_frame(buffer, 0).ok())
            .collect();
        assert_eq!(decoded.len(), 1);
        assert_eq!((decoded[0].width, decoded[0].height), (8, 8));
    }
}
