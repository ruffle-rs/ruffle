use swf::Twips;

/// Percent units for things that need to be stored as percentages.
#[derive(Copy, Clone, Debug, PartialEq, PartialOrd)]
pub struct Percent(f64);

impl Percent {
    /// Return as percentage in [0.0, 100.0].
    pub fn percent(self) -> f64 {
        self.0
    }

    /// Convert a unit proportion in [0.0, 1.0] to percentage.
    pub fn from_unit(unit: f64) -> Self {
        Self(unit * 100.0)
    }

    /// Return as unit proportion in [0.0, 1.0].
    pub fn unit(self) -> f64 {
        self.0 / 100.0
    }
}

impl From<f64> for Percent {
    fn from(percent: f64) -> Self {
        Self(percent)
    }
}

/// Degree units for things that need to be stored as degrees.
///
/// Actual degrees (0-360, or -179-180) can be stored in here by `From` and
/// `Into` coercions. No wrapping is done on the type to keep the conversion
/// lossless. To convert into radians (0-2π, or -π-π), use the `from_radians`
/// and `into_radians` methods.
///
/// No arithmetic operators are provided on degrees as most of the math they
/// are involved in should be done in unit proportions rather than percentages.
#[derive(Copy, Clone, Debug, PartialEq, PartialOrd)]
pub struct Degrees(f64);

impl Degrees {
    /// Convert a radian value into degrees.
    pub fn from_radians(rads: f64) -> Self {
        Self(rads.to_degrees())
    }

    /// Convert a degree value into radians.
    pub fn into_radians(self) -> f64 {
        self.0.to_radians()
    }
}

impl From<f64> for Degrees {
    fn from(degrees: f64) -> Self {
        Self(degrees)
    }
}

impl From<Degrees> for f64 {
    fn from(degrees: Degrees) -> Self {
        degrees.0
    }
}

/// Pixels representation in FP.
///
/// The SWF spec defines the relationship between twips and pixels (see [swf::types::Twips]),
/// but the exact conversion can differ between FP versions.
#[derive(Copy, Clone, Debug, PartialEq, PartialOrd)]
pub struct Pixels(f64);

impl Pixels {
    /// Converts twips to FP pixels.
    /// The details differ across FP versions.
    pub(crate) fn from_twips(twips: Twips, player_version: u8) -> Self {
        let twips = twips.get();
        match player_version {
            ..=9 => Self(f64::from(twips) * (1.0 / Twips::TWIPS_PER_PIXEL as f64)),
            10.. => Self(f64::from(twips) / Twips::TWIPS_PER_PIXEL as f64),
        }
    }

    /// Converts FP pixels to twips.
    /// The details differ across FP versions.
    pub(crate) fn to_twips(self, player_version: u8) -> Twips {
        let pixels = self.0;
        match player_version {
            ..=9 => {
                fn clamp_to_i64(x: f64) -> i64 {
                    if x >= i64::MIN as f64 && x <= i64::MAX as f64 {
                        x as i64
                    } else {
                        0
                    }
                }
                Twips::new(clamp_to_i64(pixels * Twips::TWIPS_PER_PIXEL as f64) as i32)
            }
            10.. => {
                fn clamp_to_i32(x: f64) -> i32 {
                    // Note: Similar to core::avm1::clamp
                    if x.is_nan() {
                        0
                    } else if x >= i32::MIN.into() && x <= i32::MAX.into() {
                        x as i32
                    } else {
                        i32::MIN
                    }
                }
                Twips::new(clamp_to_i32(pixels * Twips::TWIPS_PER_PIXEL as f64))
            }
        }
    }
}

impl From<f64> for Pixels {
    fn from(value: f64) -> Self {
        Self(value)
    }
}

impl From<Pixels> for f64 {
    fn from(pixels: Pixels) -> Self {
        pixels.0
    }
}
