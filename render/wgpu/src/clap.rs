use std::str::FromStr;

#[derive(clap::ValueEnum, Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum GraphicsBackend {
    #[default]
    Default,
    Vulkan,
    Metal,
    Dx12,
    Gl,
}

impl GraphicsBackend {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Vulkan => "vulkan",
            Self::Metal => "metal",
            Self::Dx12 => "dx12",
            Self::Gl => "gl",
        }
    }
}

impl FromStr for GraphicsBackend {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "default" => Ok(Self::Default),
            "vulkan" => Ok(Self::Vulkan),
            "metal" => Ok(Self::Metal),
            "dx12" => Ok(Self::Dx12),
            "gl" => Ok(Self::Gl),
            _ => Err(()),
        }
    }
}

impl From<GraphicsBackend> for wgpu::Backends {
    fn from(backend: GraphicsBackend) -> Self {
        match backend {
            GraphicsBackend::Default => Self::PRIMARY,
            GraphicsBackend::Vulkan => Self::VULKAN,
            GraphicsBackend::Metal => Self::METAL,
            GraphicsBackend::Dx12 => Self::DX12,
            GraphicsBackend::Gl => Self::GL,
        }
    }
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum PowerPreference {
    Low,
    #[default]
    High,
}

impl PowerPreference {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
        }
    }
}

impl FromStr for PowerPreference {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "high" => Ok(Self::High),
            "low" => Ok(Self::Low),
            _ => Err(()),
        }
    }
}

impl From<PowerPreference> for wgpu::PowerPreference {
    fn from(preference: PowerPreference) -> Self {
        match preference {
            PowerPreference::Low => Self::LowPower,
            PowerPreference::High => Self::HighPerformance,
        }
    }
}
