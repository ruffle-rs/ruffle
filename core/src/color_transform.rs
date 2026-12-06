//! Conversions of color transform values set from ActionScript

use crate::ecma_conversions::f64_to_wrapping_i16;
use swf::Fixed8;

/// Converts a color transform multiplier (e.g. `ColorTransform.redMultiplier`)
/// to the value Flash Player applies, which reads back in steps of 1/256.
///
/// The multiplier is multiplied by 256 and converted with the same rule as
/// [`color_transform_offset`], so e.g. 128 becomes -128 and 257 becomes 1.
pub fn color_transform_multiplier(value: f64, player_version: u8) -> Fixed8 {
    Fixed8::from_bits(color_transform_offset(value * 256.0, player_version))
}

/// Converts a color transform offset (e.g. `ColorTransform.redOffset`) to the
/// 16-bit value Flash Player applies.
///
/// The value is truncated toward zero to an integer, and its low 16 bits are
/// kept, so e.g. 40000 becomes -25536 and 65537 becomes 1. NaN and infinities
/// become 0. Values whose integer part is outside the `i32` range become 0 in
/// Flash Player 10 and later. Older versions reduce them modulo 2^32 (like
/// ECMAScript `ToInt32`) before keeping the low 16 bits, so e.g. 4294967301
/// becomes 5.
pub fn color_transform_offset(value: f64, player_version: u8) -> i16 {
    if player_version < 10 {
        return f64_to_wrapping_i16(value);
    }

    if value > -2147483649.0 && value < 2147483648.0 {
        value as i32 as i16
    } else {
        0
    }
}

#[cfg(test)]
mod test {
    use super::{color_transform_multiplier, color_transform_offset};
    use swf::Fixed8;

    #[test]
    fn offset() {
        for version in [9, 10] {
            assert_eq!(color_transform_offset(10.7, version), 10);
            assert_eq!(color_transform_offset(-10.7, version), -10);
            assert_eq!(color_transform_offset(40000.0, version), -25536);
            assert_eq!(color_transform_offset(-40000.0, version), 25536);
            assert_eq!(color_transform_offset(65537.0, version), 1);
            assert_eq!(color_transform_offset(2147483647.5, version), -1);
            assert_eq!(color_transform_offset(f64::NAN, version), 0);
            assert_eq!(color_transform_offset(f64::INFINITY, version), 0);
            assert_eq!(color_transform_offset(f64::NEG_INFINITY, version), 0);
        }

        assert_eq!(color_transform_offset(4294967301.0, 9), 5);
        assert_eq!(color_transform_offset(-2147483649.0, 9), -1);
        assert_eq!(color_transform_offset(1e10, 9), -7168);
        assert_eq!(color_transform_offset(4294967301.0, 10), 0);
        assert_eq!(color_transform_offset(-2147483649.0, 10), 0);
        assert_eq!(color_transform_offset(1e10, 10), 0);
    }

    #[test]
    fn multiplier() {
        for version in [9, 10] {
            assert_eq!(
                color_transform_multiplier(-3.3, version).to_f64(),
                -3.296875
            );
            assert_eq!(color_transform_multiplier(128.0, version).to_f64(), -128.0);
            assert_eq!(color_transform_multiplier(257.0, version), Fixed8::ONE);
            assert_eq!(color_transform_multiplier(f64::NAN, version), Fixed8::ZERO);
        }

        assert_eq!(color_transform_multiplier(-8388609.0, 9).to_f64(), -1.0);
        assert_eq!(color_transform_multiplier(-8388609.0, 10), Fixed8::ZERO);
    }
}
