use std::panic::catch_unwind;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;

use image::RgbaImage;
use ruffle_core::Player;
use ruffle_core::PlayerBuilder;
use ruffle_core::backend::locale::DeterministicLocaleBackend;
use ruffle_core::limits::ExecutionLimit;
use ruffle_core::tag_utils::movie_from_path;
use ruffle_render_wgpu::backend::{
    WgpuRenderBackend, create_wgpu_instance, request_adapter_and_device,
};
use ruffle_render_wgpu::descriptors::Descriptors;

use anyhow::Result;
use anyhow::anyhow;
use ruffle_render_wgpu::target::TextureTarget;
use ruffle_render_wgpu::wgpu;

use crate::audio::BufferAudioBackend;
use crate::cli::FrameSelection;
use crate::cli::Opt;
use crate::cli::SizeOpt;
use crate::player_ext::PlayerExporterExt;

pub struct Frame {
    pub image: RgbaImage,
    pub audio: Vec<f32>,
}

impl Frame {
    pub fn new(image: RgbaImage, audio: Vec<f32>) -> Self {
        Self { image, audio }
    }
}

pub struct Exporter {
    descriptors: Arc<Descriptors>,
    size: SizeOpt,
    skipframes: u32,
    frames: FrameSelection,
    force_play: bool,
}

impl Exporter {
    pub fn new(opt: &Opt) -> Result<Self> {
        let instance =
            create_wgpu_instance(opt.graphics.into(), wgpu::BackendOptions::default(), None);
        let (adapter, device, queue) = futures::executor::block_on(request_adapter_and_device(
            opt.graphics.into(),
            &instance,
            None,
            opt.power.into(),
        ))
        .map_err(|e| anyhow!(e.to_string()))?;

        let descriptors = Arc::new(Descriptors::new(instance, adapter, device, queue));

        Ok(Self {
            descriptors,
            size: opt.size,
            skipframes: opt.skipframes,
            frames: opt.frames,
            force_play: opt.force_play,
        })
    }

    pub fn start_exporting_movie(&self, swf_path: &Path) -> Result<MovieExport> {
        let movie = movie_from_path(swf_path, None).map_err(|e| anyhow!(e.to_string()))?;

        let width = self
            .size
            .width
            .map(f64::from)
            .unwrap_or_else(|| movie.width().to_pixels());
        let width = (width * self.size.scale).round() as u32;

        let height = self
            .size
            .height
            .map(f64::from)
            .unwrap_or_else(|| movie.height().to_pixels());
        let height = (height * self.size.scale).round() as u32;

        let target = TextureTarget::new(&self.descriptors.device, (width, height))
            .map_err(|e| anyhow!(e.to_string()))?;
        let player = PlayerBuilder::new()
            .with_renderer(
                WgpuRenderBackend::new(self.descriptors.clone(), target)
                    .map_err(|e| anyhow!(e.to_string()))?,
            )
            .with_audio(BufferAudioBackend::new())
            .with_locale(DeterministicLocaleBackend::default())
            .with_movie(movie)
            .with_viewport_dimensions(width, height, self.size.scale)
            .build();

        Ok(MovieExport {
            player,
            skipframes: self.skipframes,
            frames: self.frames,
            force_play: self.force_play,
        })
    }
}

pub struct MovieExport {
    player: Arc<Mutex<Player>>,
    skipframes: u32,
    frames: FrameSelection,
    force_play: bool,
}

impl MovieExport {
    pub fn total_frames(&self) -> u32 {
        self.frames.total_frames(&self.player, self.skipframes)
    }

    pub fn run_frame(&self) {
        if self.force_play {
            self.player.force_root_clip_play();
        }

        self.player
            .lock()
            .unwrap()
            .preload(&mut ExecutionLimit::none());

        self.player.lock().unwrap().run_frame();
        self.player.lock().unwrap().audio_mut().tick();
    }

    pub fn capture_frame(&self) -> Result<Frame> {
        let frame = || {
            self.player.lock().unwrap().render();
            (self.player.capture_frame(), self.player.capture_audio())
        };
        match catch_unwind(frame) {
            Ok((Some(image), audio)) => Ok(Frame::new(image, audio)),
            Ok((None, _)) => Err(anyhow!("No frame captured")),
            Err(e) => Err(anyhow!("{e:?}")),
        }
    }
}
