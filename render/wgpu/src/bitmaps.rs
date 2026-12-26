use std::collections::HashMap;

#[derive(Debug)]
pub struct BitmapSamplers {
    pub repeat_linear: wgpu::Sampler,
    pub repeat_nearest: wgpu::Sampler,
    pub clamp_linear: wgpu::Sampler,
    pub clamp_nearest: wgpu::Sampler,
    pub clamp_u_repeat_v_linear: wgpu::Sampler,
    pub clamp_u_repeat_v_nearest: wgpu::Sampler,
    pub repeat_u_clamp_v_linear: wgpu::Sampler,
    pub repeat_u_clamp_v_nearest: wgpu::Sampler,
    pub context3d: HashMap<Context3DSamplerConfig, wgpu::Sampler>,
}

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub struct Context3DSamplerConfig {
    pub wrapping: naga_agal::Wrapping,
    pub filter: naga_agal::Filter,
    pub mipmap: naga_agal::Mipmap,
}

fn create_sampler(
    device: &wgpu::Device,
    address_mode_u: wgpu::AddressMode,
    address_mode_v: wgpu::AddressMode,
    filter: wgpu::FilterMode,
    sampler_label: Option<String>,
) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: sampler_label.as_deref(),
        address_mode_u,
        address_mode_v,
        // FIXME - does this ever get used?
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: filter,
        min_filter: filter,
        mipmap_filter: match filter {
            wgpu::FilterMode::Linear => wgpu::MipmapFilterMode::Linear,
            wgpu::FilterMode::Nearest => wgpu::MipmapFilterMode::Nearest,
        },
        lod_min_clamp: 0.0,
        lod_max_clamp: 100.0,
        compare: None,
        anisotropy_clamp: 1,
        border_color: None,
    })
}

impl BitmapSamplers {
    pub fn new(device: &wgpu::Device) -> Self {
        let repeat_linear = create_sampler(
            device,
            wgpu::AddressMode::Repeat,
            wgpu::AddressMode::Repeat,
            wgpu::FilterMode::Linear,
            create_debug_label!("Repeat & Linear sampler"),
        );
        let repeat_nearest = create_sampler(
            device,
            wgpu::AddressMode::Repeat,
            wgpu::AddressMode::Repeat,
            wgpu::FilterMode::Nearest,
            create_debug_label!("Repeat & Nearest sampler"),
        );
        let clamp_linear = create_sampler(
            device,
            wgpu::AddressMode::ClampToEdge,
            wgpu::AddressMode::ClampToEdge,
            wgpu::FilterMode::Linear,
            create_debug_label!("Clamp & Linear sampler"),
        );
        let clamp_nearest = create_sampler(
            device,
            wgpu::AddressMode::ClampToEdge,
            wgpu::AddressMode::ClampToEdge,
            wgpu::FilterMode::Nearest,
            create_debug_label!("Clamp & Nearest sampler"),
        );

        let clamp_u_repeat_v_linear = create_sampler(
            device,
            wgpu::AddressMode::ClampToEdge,
            wgpu::AddressMode::Repeat,
            wgpu::FilterMode::Linear,
            create_debug_label!("Clamp U, Repeat V & Linear sampler"),
        );

        let clamp_u_repeat_v_nearest = create_sampler(
            device,
            wgpu::AddressMode::ClampToEdge,
            wgpu::AddressMode::Repeat,
            wgpu::FilterMode::Nearest,
            create_debug_label!("Clamp U, Repeat V & Nearest sampler"),
        );

        let repeat_u_clamp_v_linear = create_sampler(
            device,
            wgpu::AddressMode::Repeat,
            wgpu::AddressMode::ClampToEdge,
            wgpu::FilterMode::Linear,
            create_debug_label!("Repeat U, Clamp V & Linear sampler"),
        );

        let repeat_u_clamp_v_nearest = create_sampler(
            device,
            wgpu::AddressMode::Repeat,
            wgpu::AddressMode::ClampToEdge,
            wgpu::FilterMode::Nearest,
            create_debug_label!("Repeat U, Clamp V & Nearest sampler"),
        );

        let mut context3d = HashMap::new();
        for wrapping in [
            naga_agal::Wrapping::Clamp,
            naga_agal::Wrapping::Repeat,
            naga_agal::Wrapping::ClampURepeatV,
            naga_agal::Wrapping::RepeatUClampV,
        ] {
            for filter in [
                naga_agal::Filter::Nearest,
                naga_agal::Filter::Linear,
                naga_agal::Filter::Anisotropic2x,
                naga_agal::Filter::Anisotropic4x,
                naga_agal::Filter::Anisotropic8x,
                naga_agal::Filter::Anisotropic16x,
            ] {
                for mipmap in [
                    naga_agal::Mipmap::Disable,
                    naga_agal::Mipmap::Nearest,
                    naga_agal::Mipmap::Linear,
                ] {
                    let config = Context3DSamplerConfig {
                        wrapping,
                        filter,
                        mipmap,
                    };
                    let sampler = Self::create_context3d_sampler(device, config);
                    context3d.insert(config, sampler);
                }
            }
        }

        Self {
            repeat_linear,
            repeat_nearest,
            clamp_linear,
            clamp_nearest,
            clamp_u_repeat_v_linear,
            clamp_u_repeat_v_nearest,
            repeat_u_clamp_v_linear,
            repeat_u_clamp_v_nearest,
            context3d,
        }
    }

    pub fn get_sampler(&self, is_repeating: bool, is_smoothed: bool) -> &wgpu::Sampler {
        match (is_repeating, is_smoothed) {
            (true, true) => &self.repeat_linear,
            (true, false) => &self.repeat_nearest,
            (false, true) => &self.clamp_linear,
            (false, false) => &self.clamp_nearest,
        }
    }

    fn create_context3d_sampler(
        device: &wgpu::Device,
        config: Context3DSamplerConfig,
    ) -> wgpu::Sampler {
        let (address_mode_u, address_mode_v) = match config.wrapping {
            naga_agal::Wrapping::Clamp => (
                wgpu::AddressMode::ClampToEdge,
                wgpu::AddressMode::ClampToEdge,
            ),
            naga_agal::Wrapping::Repeat => (wgpu::AddressMode::Repeat, wgpu::AddressMode::Repeat),
            naga_agal::Wrapping::ClampURepeatV => {
                (wgpu::AddressMode::ClampToEdge, wgpu::AddressMode::Repeat)
            }
            naga_agal::Wrapping::RepeatUClampV => {
                (wgpu::AddressMode::Repeat, wgpu::AddressMode::ClampToEdge)
            }
        };
        let filter = match config.filter {
            naga_agal::Filter::Nearest => wgpu::FilterMode::Nearest,
            naga_agal::Filter::Linear
            | naga_agal::Filter::Anisotropic2x
            | naga_agal::Filter::Anisotropic4x
            | naga_agal::Filter::Anisotropic8x
            | naga_agal::Filter::Anisotropic16x => wgpu::FilterMode::Linear,
        };
        let mipmap_filter = match config.mipmap {
            naga_agal::Mipmap::Disable | naga_agal::Mipmap::Nearest => {
                wgpu::MipmapFilterMode::Nearest
            }
            naga_agal::Mipmap::Linear => wgpu::MipmapFilterMode::Linear,
        };
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u,
            address_mode_v,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter,
            lod_min_clamp: 0.0,
            lod_max_clamp: if config.mipmap == naga_agal::Mipmap::Disable {
                0.0
            } else {
                100.0
            },
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        })
    }
}
