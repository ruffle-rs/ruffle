use std::{
    fmt::{self, Display, Formatter},
    str::FromStr,
};

/// Like `swf::BlendMode`, but contains variants that cannot be read from
/// a SWF (currently, just `Shader`).
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExtendedBlendMode {
    #[default]
    Normal,
    Layer,
    Multiply,
    Screen,
    Lighten,
    Darken,
    Difference,
    Add,
    Subtract,
    Invert,
    Alpha,
    Erase,
    Overlay,
    HardLight,
    Shader,
}

impl FromStr for ExtendedBlendMode {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mode = match s {
            "normal" => Self::Normal,
            "layer" => Self::Layer,
            "multiply" => Self::Multiply,
            "screen" => Self::Screen,
            "lighten" => Self::Lighten,
            "darken" => Self::Darken,
            "difference" => Self::Difference,
            "add" => Self::Add,
            "subtract" => Self::Subtract,
            "invert" => Self::Invert,
            "alpha" => Self::Alpha,
            "erase" => Self::Erase,
            "overlay" => Self::Overlay,
            "hardlight" => Self::HardLight,
            "shader" => Self::Shader,
            _ => return Err(()),
        };
        Ok(mode)
    }
}

impl Display for ExtendedBlendMode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match *self {
            Self::Normal => "normal",
            Self::Layer => "layer",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Lighten => "lighten",
            Self::Darken => "darken",
            Self::Difference => "difference",
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Invert => "invert",
            Self::Alpha => "alpha",
            Self::Erase => "erase",
            Self::Overlay => "overlay",
            Self::HardLight => "hardlight",
            Self::Shader => "shader",
        };
        f.write_str(s)
    }
}

impl From<swf::BlendMode> for ExtendedBlendMode {
    fn from(b: swf::BlendMode) -> Self {
        match b {
            swf::BlendMode::Normal => Self::Normal,
            swf::BlendMode::Layer => Self::Layer,
            swf::BlendMode::Multiply => Self::Multiply,
            swf::BlendMode::Screen => Self::Screen,
            swf::BlendMode::Lighten => Self::Lighten,
            swf::BlendMode::Darken => Self::Darken,
            swf::BlendMode::Difference => Self::Difference,
            swf::BlendMode::Add => Self::Add,
            swf::BlendMode::Subtract => Self::Subtract,
            swf::BlendMode::Invert => Self::Invert,
            swf::BlendMode::Alpha => Self::Alpha,
            swf::BlendMode::Erase => Self::Erase,
            swf::BlendMode::Overlay => Self::Overlay,
            swf::BlendMode::HardLight => Self::HardLight,
        }
    }
}

impl TryInto<swf::BlendMode> for ExtendedBlendMode {
    type Error = ();
    fn try_into(self) -> Result<swf::BlendMode, Self::Error> {
        match self {
            Self::Normal => Ok(swf::BlendMode::Normal),
            Self::Layer => Ok(swf::BlendMode::Layer),
            Self::Multiply => Ok(swf::BlendMode::Multiply),
            Self::Screen => Ok(swf::BlendMode::Screen),
            Self::Lighten => Ok(swf::BlendMode::Lighten),
            Self::Darken => Ok(swf::BlendMode::Darken),
            Self::Difference => Ok(swf::BlendMode::Difference),
            Self::Add => Ok(swf::BlendMode::Add),
            Self::Subtract => Ok(swf::BlendMode::Subtract),
            Self::Invert => Ok(swf::BlendMode::Invert),
            Self::Alpha => Ok(swf::BlendMode::Alpha),
            Self::Erase => Ok(swf::BlendMode::Erase),
            Self::Overlay => Ok(swf::BlendMode::Overlay),
            Self::HardLight => Ok(swf::BlendMode::HardLight),
            Self::Shader => Err(()),
        }
    }
}
