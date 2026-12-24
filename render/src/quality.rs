use ruffle_wstr::{FromWStr, WStr};
use std::fmt;
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// The quality setting of the `Stage`.
///
/// In the Flash Player, this settings affects anti-aliasing and bitmap smoothing.
/// These settings currently have no effect in Ruffle, but the active setting is still stored.
/// [StageQuality in the AS3 Reference](https://help.adobe.com/en_US/FlashPlatform/reference/actionscript/3/flash/display/StageQuality.html)
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageQuality {
    /// No anti-aliasing, and bitmaps are never smoothed.
    Low,

    /// 2x anti-aliasing.
    Medium,

    /// 4x anti-aliasing.
    #[default]
    High,

    /// 4x anti-aliasing with high quality downsampling.
    /// Bitmaps will use high quality downsampling when scaled down.
    /// Despite the name, this is not the best quality setting as 8x8 and 16x16 modes were added to
    /// Flash Player 11.3.
    Best,

    /// 8x anti-aliasing.
    /// Bitmaps will use high quality downsampling when scaled down.
    High8x8,

    /// 8x anti-aliasing done in linear sRGB space.
    /// Bitmaps will use high quality downsampling when scaled down.
    High8x8Linear,

    /// 16x anti-aliasing.
    /// Bitmaps will use high quality downsampling when scaled down.
    High16x16,

    /// 16x anti-aliasing done in linear sRGB space.
    /// Bitmaps will use high quality downsampling when scaled down.
    High16x16Linear,
}

impl StageQuality {
    /// Returns the string representing the quality setting as returned by AVM1 `_quality` and
    /// AVM2 `Stage.quality`.
    pub fn into_avm_str(self) -> &'static str {
        // Flash Player always returns quality in uppercase, despite the AVM2 `StageQuality` being
        // lowercase.
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Best => "BEST",
            // The linear sRGB quality settings are not returned even if they are active.
            Self::High8x8 | Self::High8x8Linear => "8X8",
            Self::High16x16 | Self::High16x16Linear => "16X16",
        }
    }

    /// Returns the preferred anti-aliasing sample count for this quality
    pub fn sample_count(self) -> u32 {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 4,
            Self::Best => 4,
            Self::High8x8 => 8,
            Self::High8x8Linear => 8,
            Self::High16x16 => 16,
            Self::High16x16Linear => 16,
        }
    }
}

impl Display for StageQuality {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // Match string values returned by AS.
        let s = match *self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Best => "best",
            Self::High8x8 => "8x8",
            Self::High8x8Linear => "8x8linear",
            Self::High16x16 => "16x16",
            Self::High16x16Linear => "16x16linear",
        };
        f.write_str(s)
    }
}

pub struct StageQualityError;

impl FromStr for StageQuality {
    type Err = StageQualityError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let quality = match s {
            "low" => Self::Low,
            "medium" => Self::Medium,
            "high" => Self::High,
            "best" => Self::Best,
            "8x8" => Self::High8x8,
            "8x8linear" => Self::High8x8Linear,
            "16x16" => Self::High16x16,
            "16x16linear" => Self::High16x16Linear,
            _ => return Err(StageQualityError),
        };
        Ok(quality)
    }
}

impl FromWStr for StageQuality {
    type Err = StageQualityError;

    fn from_wstr(s: &WStr) -> Result<Self, Self::Err> {
        if s.eq_ignore_case(WStr::from_units(b"low")) {
            Ok(Self::Low)
        } else if s.eq_ignore_case(WStr::from_units(b"medium")) {
            Ok(Self::Medium)
        } else if s.eq_ignore_case(WStr::from_units(b"high")) {
            Ok(Self::High)
        } else if s.eq_ignore_case(WStr::from_units(b"best")) {
            Ok(Self::Best)
        } else if s.eq_ignore_case(WStr::from_units(b"8x8")) {
            Ok(Self::High8x8)
        } else if s.eq_ignore_case(WStr::from_units(b"8x8linear")) {
            Ok(Self::High8x8Linear)
        } else if s.eq_ignore_case(WStr::from_units(b"16x16")) {
            Ok(Self::High16x16)
        } else if s.eq_ignore_case(WStr::from_units(b"16x16linear")) {
            Ok(Self::High16x16Linear)
        } else {
            Err(StageQualityError)
        }
    }
}
