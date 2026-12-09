use crate::{
    config::PixelFormat,
    hardware::{VideoMode, VideoModes},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Generation(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ModeQuery {
    pub camera: u32,
    generation: Generation,
}

#[derive(Default)]
pub(super) struct ModeSelection {
    generation: Generation,
    camera: Option<u32>,
    pending: Option<ModeQuery>,
    pub loaded: bool,
    pub modes: Vec<VideoMode>,
    pub notes: Vec<String>,
    pub error: Option<String>,
    pub resolution: Option<(u32, u32)>,
    pub fps: Option<u32>,
    pub format: Option<PixelFormat>,
}

impl ModeSelection {
    pub fn invalidate(&mut self, camera: Option<u32>) {
        *self = Self {
            generation: Generation(self.generation.0.wrapping_add(1)),
            camera,
            ..Self::default()
        };
    }

    pub fn begin(&mut self, camera: u32) -> ModeQuery {
        self.invalidate(Some(camera));
        let query = ModeQuery {
            camera,
            generation: self.generation,
        };
        self.pending = Some(query);
        query
    }

    pub fn loading(&self) -> bool {
        self.pending.is_some()
    }

    pub fn complete(&mut self, query: ModeQuery, result: Result<VideoModes, String>) {
        if self.pending != Some(query) || self.camera != Some(query.camera) {
            return;
        }
        self.pending = None;
        match result {
            Ok(mut discovered) => {
                discovered.modes.sort();
                discovered.modes.dedup();
                self.modes = discovered.modes;
                self.notes = discovered.notes;
                self.loaded = true;
                if let Some(mode) = self
                    .modes
                    .iter()
                    .filter(|mode| {
                        mode.width == 1920
                            && mode.height == 1080
                            && mode.format == PixelFormat::Mjpeg
                    })
                    .max_by_key(|mode| mode.fps)
                    .copied()
                {
                    self.resolution = Some((mode.width, mode.height));
                    self.fps = Some(mode.fps);
                    self.format = Some(mode.format);
                }
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub fn select_resolution(&mut self, resolution: Option<(u32, u32)>) {
        self.resolution = resolution;
        let rates = self.rates();
        if !self.fps.is_some_and(|fps| rates.contains(&fps)) {
            self.fps = self
                .modes
                .iter()
                .filter(|mode| {
                    Some((mode.width, mode.height)) == resolution
                        && mode.format == PixelFormat::Mjpeg
                })
                .map(|mode| mode.fps)
                .max()
                .or_else(|| rates.last().copied());
        }
        self.select_fps(self.fps);
    }

    pub fn select_fps(&mut self, fps: Option<u32>) {
        self.fps = fps;
        let formats = self.formats();
        if !self.format.is_some_and(|format| formats.contains(&format)) {
            self.format = if formats.contains(&PixelFormat::Mjpeg) {
                Some(PixelFormat::Mjpeg)
            } else if formats.len() == 1 {
                formats.first().copied()
            } else {
                None
            };
        }
    }

    pub fn resolutions(&self) -> std::collections::BTreeSet<(u32, u32)> {
        self.modes
            .iter()
            .map(|mode| (mode.width, mode.height))
            .collect()
    }

    pub fn rates(&self) -> std::collections::BTreeSet<u32> {
        self.modes
            .iter()
            .filter(|mode| Some((mode.width, mode.height)) == self.resolution)
            .map(|mode| mode.fps)
            .collect()
    }

    pub fn formats(&self) -> std::collections::BTreeSet<PixelFormat> {
        self.modes
            .iter()
            .filter(|mode| {
                Some((mode.width, mode.height)) == self.resolution && Some(mode.fps) == self.fps
            })
            .map(|mode| mode.format)
            .collect()
    }

    pub fn selected_mode(&self, camera: Option<u32>) -> Option<VideoMode> {
        if self.loading() || !self.loaded || self.camera != camera {
            return None;
        }
        let (width, height) = self.resolution?;
        let mode = VideoMode {
            width,
            height,
            fps: self.fps?,
            format: self.format?,
        };
        self.modes.contains(&mode).then_some(mode)
    }
}
