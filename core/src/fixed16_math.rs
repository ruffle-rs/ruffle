//! Fixed-point math FP uses in place of floating-point math

use swf::Fixed16;

// Angles are in 1/65536 deg.
const ONE_DEGREE: i64 = Fixed16::ONE.get() as i64;
const TABLE_STEP: i64 = ONE_DEGREE / 4;
const QUADRANT: i64 = 90 * ONE_DEGREE;

// floor(sin * 2^31) every 0.25 deg from 0 to 90 deg.
const SIN_TABLE: [u32; 361] = {
    let mut table = [0; 361];
    let mut i = 0;
    while i <= 360 {
        // f64::sin isn't const and depends on the platform's libm, so these are Taylor
        // series. Past 45 deg it's cos(90 deg - angle), so 90 deg comes out as exactly 1.
        let is_sin = i <= 180;
        let quarters = if is_sin { i } else { 360 - i };
        let x = quarters as f64 * 0.25 * (std::f64::consts::PI / 180.0);

        let mut sum = 1.0;
        // Any k from 7 to 15 gives the same table.
        let mut k = 8;
        while k > 0 {
            let n = if is_sin { 2 * k } else { 2 * k - 1 };
            sum = 1.0 - x * x / ((n * (n + 1)) as f64) * sum;
            k -= 1;
        }

        let value = if is_sin { x * sum } else { sum };
        table[i] = (value * (1u64 << 31) as f64) as u32;
        i += 1;
    }

    table
};

/// `Fixed16` operations that work like FP's.
pub trait Fixed16Ext: Sized {
    /// Truncates and maps NaN to 0 like `from_f64`, but values out of range become
    /// [`Fixed16::MIN`], even positive ones.
    fn from_f64_or_min(value: f64) -> Self;

    /// Multiplies and rounds to nearest, with ties upward. `*` truncates instead.
    /// Wraps on overflow.
    fn rounding_mul(self, other: Self) -> Self;

    /// The sine and cosine of an angle in degrees, interpolated from FP's reverse engineered table.
    fn sin_cos_degrees(self) -> (Self, Self);
}

impl Fixed16Ext for Fixed16 {
    fn from_f64_or_min(value: f64) -> Self {
        if value.abs() >= 32768.0 {
            Self::MIN
        } else {
            Self::from_f64(value)
        }
    }

    fn rounding_mul(self, other: Self) -> Self {
        let half = 1 << (Self::FRACTIONAL_BITS - 1);
        let product =
            (i64::from(self.get()) * i64::from(other.get()) + half) >> Self::FRACTIONAL_BITS;

        Self::from_bits(product as i32)
    }

    fn sin_cos_degrees(self) -> (Self, Self) {
        let sin = |angle: i64| {
            let angle = angle.rem_euclid(4 * QUADRANT);
            let value = match angle / QUADRANT {
                0 => sin_first_quadrant(angle),
                1 => sin_first_quadrant(2 * QUADRANT - angle),
                2 => -sin_first_quadrant(angle - 2 * QUADRANT),
                _ => -sin_first_quadrant(4 * QUADRANT - angle),
            };

            Self::from_bits(value as i32)
        };

        let angle = i64::from(self.get());

        (sin(angle), sin(angle + QUADRANT))
    }
}

fn sin_first_quadrant(angle: i64) -> i64 {
    let (index, leftover) = ((angle / TABLE_STEP) as usize, angle % TABLE_STEP);
    // At exactly 90 deg there's no next entry.
    let (current, next) = (
        i64::from(SIN_TABLE[index]),
        i64::from(SIN_TABLE[(index + 1).min(SIN_TABLE.len() - 1)]),
    );

    // Divides by a whole degree, not the table step, as FP does.
    let interpolated = current + ((next - current) * leftover + ONE_DEGREE / 2) / ONE_DEGREE;

    // sin * 2^31 to sin * 2^16, rounded.
    const SHIFT: u8 = 31 - Fixed16::FRACTIONAL_BITS;
    (interpolated + (1 << (SHIFT - 1))) >> SHIFT
}
