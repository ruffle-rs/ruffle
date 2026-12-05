use crate::backends::{FontRendererKind, TestAudioBackend};
use crate::environment::{Environment, RenderInterface};
use crate::options::RenderOptions;
use crate::util::read_bytes;
use anyhow::{Context, bail};
use ruffle_core::air::AirApplication;
use ruffle_core::config::NetworkingAccessMode;
use ruffle_core::tag_utils::SwfMovieData;
use ruffle_core::{PlayerBuilder, PlayerMode, PlayerRuntime, Runtime};
use ruffle_render::backend::{RenderBackend, ViewportDimensions};
use serde::Deserialize;
use std::time::Duration;
use vfs::VfsPath;

#[derive(Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct PlayerOptions {
    max_execution_duration: Option<Duration>,
    viewport_dimensions: Option<ViewportDimensions>,
    with_renderer: Option<RenderOptions>,
    with_audio: bool,
    with_video: bool,
    runtime: PlayerRuntime,
    air_descriptor: Option<String>,
    version: Option<u8>,
    mode: Option<PlayerMode>,
    allow_networking: Option<NetworkingAccessMode>,
    with_default_font: bool,
    device_font_renderer: FontRendererKind,
}

impl PlayerOptions {
    pub fn setup(
        &self,
        mut player_builder: PlayerBuilder,
        test_directory: &VfsPath,
    ) -> anyhow::Result<PlayerBuilder> {
        if let Some(max_execution_duration) = self.max_execution_duration {
            player_builder = player_builder.with_max_execution_duration(max_execution_duration);
        }

        if let Some(render_options) = &self.with_renderer {
            player_builder = player_builder.with_quality(render_options.quality());
        }

        if self.with_audio {
            player_builder = player_builder.with_audio(TestAudioBackend::default());
        }

        let runtime = match (self.runtime, &self.air_descriptor) {
            (PlayerRuntime::FlashPlayer, None) => Runtime::FlashPlayer,
            (PlayerRuntime::AIR, None) => Runtime::Air(AirApplication::placeholder()),
            (PlayerRuntime::AIR, Some(path)) => {
                let descriptor = read_bytes(&test_directory.join(path)?)?;
                let air_application = AirApplication::from_descriptor(&descriptor)
                    .with_context(|| format!("Invalid AIR application descriptor {path}"))?;

                Runtime::Air(air_application)
            }
            (PlayerRuntime::FlashPlayer, Some(_)) => {
                bail!("air_descriptor requires runtime = \"AIR\"")
            }
        };

        player_builder = player_builder
            .with_runtime(runtime)
            .with_player_version(self.version)
            .with_allow_networking(self.allow_networking.unwrap_or(NetworkingAccessMode::All))
            // Assume flashplayerdebugger is used in tests
            .with_player_mode(self.mode.unwrap_or(PlayerMode::Debug))
            .with_default_font(self.with_default_font);

        if self.with_video {
            #[cfg(feature = "ruffle_video_external")]
            {
                let current_exe = std::env::current_exe()?;
                let directory = current_exe.parent().expect("Executable parent dir");

                use ruffle_video_external::{
                    backend::ExternalVideoBackend, decoder::openh264::OpenH264Codec,
                };
                let openh264 = OpenH264Codec::load(directory)
                    .map_err(|e| anyhow::anyhow!("Couldn't load OpenH264: {e}"))?;

                player_builder =
                    player_builder.with_video(ExternalVideoBackend::new_with_openh264(openh264));
            }

            #[cfg(all(
                not(feature = "ruffle_video_external"),
                feature = "ruffle_video_software"
            ))]
            {
                player_builder = player_builder
                    .with_video(ruffle_video_software::backend::SoftwareVideoBackend::new());
            }
        }

        Ok(player_builder)
    }

    pub fn can_run(&self, check_renderer: bool, environment: &impl Environment) -> bool {
        if let Some(render) = &self.with_renderer {
            // If we don't actually want to check the renderer (ie we're just listing potential tests),
            // don't spend the cost to create it
            if check_renderer && !render.optional && !environment.is_render_supported(render) {
                return false;
            }
        }
        self.device_font_renderer.can_run()
    }

    pub fn device_font_renderer(&self) -> FontRendererKind {
        self.device_font_renderer
    }

    pub fn viewport_dimensions(&self, movie: &SwfMovieData) -> ViewportDimensions {
        self.viewport_dimensions
            .unwrap_or_else(|| ViewportDimensions {
                width: movie.width().to_pixels() as u32,
                height: movie.height().to_pixels() as u32,
                scale_factor: 1.0,
            })
    }

    pub fn create_renderer(
        &self,
        environment: &impl Environment,
        dimensions: ViewportDimensions,
    ) -> Option<(Box<dyn RenderInterface>, Box<dyn RenderBackend>)> {
        if self.with_renderer.is_some() {
            environment.create_renderer(dimensions.width, dimensions.height)
        } else {
            None
        }
    }

    pub fn version(&self) -> Option<u8> {
        self.version
    }
}
