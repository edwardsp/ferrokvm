use crate::config::PixelFormat;
use nokhwa::utils::{CameraFormat, FrameFormat, Resolution};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VideoMode {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub format: PixelFormat,
}

#[derive(Clone, Debug, Default)]
pub struct VideoModes {
    pub modes: Vec<VideoMode>,
    pub notes: Vec<String>,
}

impl PixelFormat {
    pub(crate) fn frame_format(self) -> FrameFormat {
        match self {
            Self::Mjpeg => FrameFormat::MJPEG,
            Self::Yuyv => FrameFormat::YUYV,
            Self::Nv12 => FrameFormat::NV12,
            Self::Rgb => FrameFormat::RAWRGB,
            Self::Bgr => FrameFormat::RAWBGR,
            Self::Gray => FrameFormat::GRAY,
        }
    }
}

impl VideoMode {
    pub(crate) fn camera_format(self) -> CameraFormat {
        CameraFormat::new(
            Resolution::new(self.width, self.height),
            self.format.frame_format(),
            self.fps,
        )
    }
}

pub fn list_video_modes(index: u32) -> anyhow::Result<VideoModes> {
    platform_modes(index)
}

#[cfg(target_os = "linux")]
fn platform_modes(index: u32) -> anyhow::Result<VideoModes> {
    use anyhow::Context;
    use v4l::{frameinterval::FrameIntervalEnum, framesize::FrameSizeEnum, video::Capture, Device};
    let device = Device::new(usize::try_from(index)?)
        .context("opening video device to read supported modes (no streaming)")?;
    let mut result = VideoModes::default();
    for descriptor in device.enum_formats()? {
        let format = match &descriptor.fourcc.repr {
            b"MJPG" => PixelFormat::Mjpeg,
            b"YUYV" => PixelFormat::Yuyv,
            b"NV12" => PixelFormat::Nv12,
            b"RGB3" => PixelFormat::Rgb,
            b"BGR3" => PixelFormat::Bgr,
            b"GREY" | b"GRAY" => PixelFormat::Gray,
            _ => continue,
        };
        for size in device.enum_framesizes(descriptor.fourcc)? {
            let size = match size.size {
                FrameSizeEnum::Discrete(size) => size,
                FrameSizeEnum::Stepwise(_) => {
                    result.notes.push(format!(
                        "{} has a continuous/stepwise size range; only discrete modes are listed.",
                        descriptor.fourcc
                    ));
                    continue;
                }
            };
            for interval in
                device.enum_frameintervals(descriptor.fourcc, size.width, size.height)?
            {
                let rate = match interval.interval {
                    FrameIntervalEnum::Discrete(rate) => rate,
                    FrameIntervalEnum::Stepwise(_) => {
                        result.notes.push(format!(
                            "{}x{} {} has a frame-interval range; only discrete rates are listed.",
                            size.width, size.height, descriptor.fourcc
                        ));
                        continue;
                    }
                };
                if let Some(fps) = integer_fps(rate.numerator, rate.denominator) {
                    result.modes.push(VideoMode {
                        width: size.width,
                        height: size.height,
                        fps,
                        format,
                    });
                } else {
                    result.notes.push(format!("{}x{} {} has fractional FPS {}/{} unsupported by the current capture backend.", size.width, size.height, descriptor.fourcc, rate.denominator, rate.numerator));
                }
            }
        }
    }
    result.modes.sort();
    result.modes.dedup();
    result.notes.sort();
    result.notes.dedup();
    Ok(result)
}

#[cfg(not(target_os = "linux"))]
fn platform_modes(index: u32) -> anyhow::Result<VideoModes> {
    use nokhwa::{
        utils::{CameraIndex, RequestedFormat, RequestedFormatType},
        Camera,
    };
    super::capture::authorize_camera()?;
    let mut camera = Camera::new(
        CameraIndex::Index(index),
        RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::None),
    )?;
    let modes = camera
        .compatible_camera_formats()?
        .into_iter()
        .map(|mode| VideoMode {
            width: mode.width(),
            height: mode.height(),
            fps: mode.frame_rate(),
            format: match mode.format() {
                FrameFormat::MJPEG => PixelFormat::Mjpeg,
                FrameFormat::YUYV => PixelFormat::Yuyv,
                FrameFormat::NV12 => PixelFormat::Nv12,
                FrameFormat::RAWRGB => PixelFormat::Rgb,
                FrameFormat::RAWBGR => PixelFormat::Bgr,
                FrameFormat::GRAY => PixelFormat::Gray,
            },
        })
        .collect();
    Ok(VideoModes { modes, notes: vec!["Querying modes may negotiate an initial camera format on this platform; no stream is started.".into()] })
}

#[cfg(any(target_os = "linux", test))]
fn integer_fps(numerator: u32, denominator: u32) -> Option<u32> {
    if numerator == 0 || denominator == 0 || !denominator.is_multiple_of(numerator) {
        return None;
    }
    Some(denominator / numerator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_are_exact_not_rounded_into_unsupported_modes() {
        assert_eq!(integer_fps(1, 30), Some(30));
        assert_eq!(integer_fps(2, 60), Some(30));
        assert_eq!(integer_fps(1001, 30000), None);
        assert_eq!(integer_fps(0, 30), None);
    }

    #[test]
    fn selected_mode_keeps_resolution_rate_and_encoding() {
        let mode = VideoMode {
            width: 1920,
            height: 1080,
            fps: 30,
            format: PixelFormat::Mjpeg,
        };
        let format = mode.camera_format();
        assert_eq!(
            (
                format.width(),
                format.height(),
                format.frame_rate(),
                format.format()
            ),
            (1920, 1080, 30, FrameFormat::MJPEG)
        );
    }
}
