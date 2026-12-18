//! AVM2 values

use crate::avm2::activation::Activation;
use crate::avm2::error::{self};
use crate::avm2::error::{
    make_error_1006, make_error_1007, make_error_1034, make_error_1050, make_error_1064,
    make_error_1115,
};
use crate::avm2::function::{FunctionArgs, exec};
use crate::avm2::index::ArrayIndex;
use crate::avm2::object::{NamespaceObject, Object, TObject};
use crate::avm2::property::Property;
use crate::avm2::script::TranslationUnit;
use crate::avm2::vtable::VTable;
use crate::avm2::{Error, Multiname};
use crate::ecma_conversions::{f64_to_wrapping_i32, f64_to_wrapping_u32};
use crate::string::{AvmAtom, AvmString, WStr};
use gc_arena::Collect;
use num_bigint::BigInt;
use num_traits::{ToPrimitive, Zero};
use ruffle_macros::istr;
use std::hash::{Hash, Hasher};
use std::mem::size_of;
use swf::avm2::types::DefaultValue as AbcDefaultValue;

use super::class::Class;
use super::e4x::E4XNode;

/// Indicate what kind of primitive coercion would be preferred when coercing
/// objects.
#[derive(Eq, PartialEq)]
pub enum Hint {
    /// Prefer string coercion (e.g. call `toString` preferentially over
    /// `valueOf`)
    String,

    /// Prefer numerical coercion (e.g. call `valueOf` preferentially over
    /// `toString`)
    Number,
}

/// An AVM2 value.
#[derive(Clone, Copy, Collect, Debug)]
#[collect(no_drop)]
pub enum Value<'gc> {
    Undefined,
    Null,
    Bool(bool),

    /// Numbers that are representable as ints are equivalent to
    /// [`Value::Integer`]. See [`Value::normalize`] for details.
    Number(f64),

    /// All integers are equivalent to [`Value::Number`].
    /// See [`Value::normalize`] for details.
    Integer(i32),

    String(AvmString<'gc>),
    Object(Object<'gc>),
}

// This type is used very frequently, so make sure it doesn't unexpectedly grow.
const _: () = assert!(size_of::<Value<'_>>() <= 16);

impl<'gc> From<AvmString<'gc>> for Value<'gc> {
    #[inline(always)]
    fn from(string: AvmString<'gc>) -> Self {
        Value::String(string)
    }
}

impl<'gc> From<AvmAtom<'gc>> for Value<'gc> {
    #[inline(always)]
    fn from(atom: AvmAtom<'gc>) -> Self {
        Value::String(atom.into())
    }
}

impl From<bool> for Value<'_> {
    #[inline(always)]
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

impl<'gc, T> From<T> for Value<'gc>
where
    Object<'gc>: From<T>,
{
    #[inline(always)]
    fn from(value: T) -> Self {
        Value::Object(Object::from(value))
    }
}

impl From<f64> for Value<'_> {
    #[inline(always)]
    fn from(value: f64) -> Self {
        Value::Number(value)
    }
}

impl From<f32> for Value<'_> {
    #[inline(always)]
    fn from(value: f32) -> Self {
        Value::Number(f64::from(value))
    }
}

impl From<u8> for Value<'_> {
    #[inline(always)]
    fn from(value: u8) -> Self {
        Value::Integer(i32::from(value))
    }
}

impl From<i8> for Value<'_> {
    #[inline(always)]
    fn from(value: i8) -> Self {
        Value::Integer(i32::from(value))
    }
}

impl From<i16> for Value<'_> {
    #[inline(always)]
    fn from(value: i16) -> Self {
        Value::Integer(i32::from(value))
    }
}

impl From<u16> for Value<'_> {
    #[inline(always)]
    fn from(value: u16) -> Self {
        Value::Integer(i32::from(value))
    }
}

impl From<i32> for Value<'_> {
    #[inline(always)]
    fn from(value: i32) -> Self {
        Value::Integer(value)
    }
}

impl From<u32> for Value<'_> {
    #[inline(always)]
    fn from(value: u32) -> Self {
        if let Some(value) = value.to_i32() {
            Value::Integer(value)
        } else {
            Value::Number(value as f64)
        }
    }
}

fn fits_in_value_integer_i32(value: i32) -> bool {
    value < (1 << 28) && value >= -(1 << 28)
}

/// Strips leading whitespace.
fn skip_spaces(s: &mut &WStr) {
    *s = s.trim_start_matches(|c| {
        matches!(
            c,
            0x20 | 0x09 | 0x0d | 0x0a | 0x0c | 0x0b | 0x2000
                ..=0x200b | 0x2028 | 0x2029 | 0x205f | 0x3000
        )
    });
}

/// Consumes an optional sign character.
/// Returns whether a minus sign was consumed.
fn parse_sign(s: &mut &WStr) -> bool {
    if let Some(after_sign) = s.strip_prefix(b'-') {
        *s = after_sign;
        true
    } else if let Some(after_sign) = s.strip_prefix(b'+') {
        *s = after_sign;
        false
    } else {
        false
    }
}

/// Converts a `WStr` to an integer (as an `f64`).
///
/// This function might fail for some invalid inputs, by returning `f64::NAN`.
///
/// `radix` is only valid in the range `2..=36`, plus the special `0` value, which means the
/// radix is inferred from the string; hexadecimal if it starts with a `0x` prefix (case
/// insensitive), or decimal otherwise.
/// `strict` tells whether to fail on trailing garbage, or ignore it.
pub fn string_to_int(mut s: &WStr, mut radix: i32, strict: bool) -> f64 {
    // Allow leading whitespace.
    skip_spaces(&mut s);

    let is_negative = parse_sign(&mut s);

    if radix == 16 || radix == 0 {
        if let Some(after_0x) = s
            .strip_prefix(WStr::from_units(b"0x"))
            .or_else(|| s.strip_prefix(WStr::from_units(b"0X")))
        {
            // Consume hexadecimal prefix.
            s = after_0x;

            // Explicit hexadecimal.
            radix = 16;
        } else if radix == 0 {
            // Default to decimal.
            radix = 10;
        }
    }

    // Fail on invalid radix or blank string.
    if !(2..=36).contains(&radix) || s.is_empty() {
        return f64::NAN;
    }

    // Actual number parsing.
    let mut result = 0.0;
    let start = s;
    s = s.trim_start_matches(|c| {
        match u8::try_from(c)
            .ok()
            .and_then(|c| char::from(c).to_digit(radix as u32))
        {
            Some(digit) => {
                result *= f64::from(radix);
                result += f64::from(digit);
                true
            }
            None => false,
        }
    });

    // Fail if we got no digits.
    // TODO: Compare by reference instead?
    if s.len() == start.len() {
        return f64::NAN;
    }

    if strict {
        // Allow trailing whitespace.
        skip_spaces(&mut s);

        // Fail if we got digits, but we're in strict mode and not at end of string.
        if !s.is_empty() {
            return f64::NAN;
        }
    }

    // Apply sign.
    if is_negative {
        result = -result;
    }

    // We should only return integers and +/-Infinity.
    debug_assert!(result.is_infinite() || result.fract() == 0.0);
    result
}

/// Converts a `WStr` to an `f64`.
///
/// This function might fail for some invalid inputs, by returning `None`.
///
/// `strict` typically tells whether to behave like `Number()` or `parseFloat()`:
/// * `strict == true` fails on trailing garbage, but interprets blank strings (which are empty or consist only of whitespace) as zero.
/// * `strict == false` ignores trailing garbage, but fails on blank strings.
pub fn string_to_f64(mut s: &WStr, swf_version: u8, strict: bool) -> Option<f64> {
    fn is_ascii_digit(c: u16) -> bool {
        u8::try_from(c).is_ok_and(|c| c.is_ascii_digit())
    }

    fn to_decimal_digit(c: u16) -> Option<u32> {
        u8::try_from(c)
            .ok()
            .and_then(|c| char::from(c).to_digit(10))
    }

    // Allow leading whitespace.
    skip_spaces(&mut s);

    // Handle blank strings as described above.
    if s.is_empty() {
        return if strict { Some(0.0) } else { None };
    }

    // Parse sign.
    let is_negative = parse_sign(&mut s);
    let after_sign = s;

    // Count digits before decimal point.
    s = s.trim_start_matches(is_ascii_digit);
    let mut total_digits = after_sign.len() - s.len();

    // Count digits after decimal point.
    if let Some(after_dot) = s.strip_prefix(b'.') {
        s = after_dot;
        s = s.trim_start_matches(is_ascii_digit);
        total_digits += after_dot.len() - s.len();
    }

    // Handle exponent.
    let mut exponent: i32 = 0;
    if let Some(after_e) = s.strip_prefix(b"eE".as_ref()) {
        s = after_e;

        // Parse exponent sign.
        let exponent_is_negative = parse_sign(&mut s);

        // Fail if string ends with "e-" with no exponent value specified.
        if exponent_is_negative && s.is_empty() {
            return None;
        }

        // Parse exponent itself.
        s = s.trim_start_matches(|c| match to_decimal_digit(c) {
            Some(digit) => {
                exponent = exponent.wrapping_mul(10);
                exponent = exponent.wrapping_add(digit as i32);
                true
            }
            None => false,
        });

        // Apply exponent sign.
        if exponent_is_negative {
            exponent = exponent.wrapping_neg();
        }
    }

    // Allow trailing whitespace.
    skip_spaces(&mut s);

    // If we got no digits, check for Infinity/-Infinity. Otherwise fail.
    if total_digits == 0 {
        if let Some(after_infinity) = s.strip_prefix(WStr::from_units(b"Infinity")) {
            s = after_infinity;

            // Allow end of string or a whitespace. Otherwise fail.
            if !s.is_empty() {
                skip_spaces(&mut s);
                // TODO: Compare by reference instead?
                if s.len() == after_infinity.len() {
                    return None;
                }
            }

            let result = if is_negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
            return Some(result);
        }
        return None;
    }

    // Fail if we got digits, but we're in strict mode and not at end of string or at a null character.
    if strict && !s.is_empty() && !s.starts_with(b'\0') {
        return None;
    }

    // Bug compatibility: https://bugzilla.mozilla.org/show_bug.cgi?id=513018
    let s = if swf_version >= 11 {
        &after_sign[..after_sign.len() - s.len()]
    } else {
        after_sign
    };

    // Finally, calculate the result.
    let mut result = if total_digits > 15 {
        // With more than 15 digits, avmplus uses integer arithmetic to avoid rounding errors.
        let mut result: BigInt = Zero::zero();
        let mut decimal_digits = -1;
        for c in s {
            if let Some(digit) = to_decimal_digit(c) {
                if decimal_digits != -1 {
                    decimal_digits += 1;
                }

                result *= 10;
                result += i64::from(digit);
            } else if c == b'.' as u16 {
                decimal_digits = 0;
            } else {
                break;
            }
        }

        if decimal_digits > 0 {
            exponent -= decimal_digits;
        }

        if exponent > 0 && exponent <= 18 {
            // `i64::pow(10, 18)` is the largest power of ten that fits in an
            // `i64`, so scaling the `BigInt` here stays exact.
            result *= i64::pow(10, exponent as u32);
            result.to_f64().unwrap_or(f64::NAN)
        } else if exponent > 0 {
            // Scaling in `i64` would overflow; scale in `f64` instead, like
            // the <=15-digit path below. A zero mantissa must stay zero even
            // when the power of ten overflows to infinity.
            let result = result.to_f64().unwrap_or(f64::NAN);
            if result == 0.0 {
                0.0
            } else {
                result * f64::powi(10.0, exponent)
            }
        } else {
            result.to_f64().unwrap_or(f64::NAN)
        }
    } else {
        let mut result = 0.0;
        let mut decimal_digits = -1;
        for c in s {
            if let Some(digit) = to_decimal_digit(c) {
                if decimal_digits != -1 {
                    decimal_digits += 1;
                }

                result *= 10.0;
                result += digit as f64;
            } else if c == b'.' as u16 {
                decimal_digits = 0;
            } else {
                break;
            }
        }

        if decimal_digits > 0 {
            exponent -= decimal_digits;
        }

        if exponent > 0 {
            result *= f64::powi(10.0, exponent);
        }

        result
    };

    if exponent < 0 {
        if exponent < -307 {
            let diff = exponent + 307;
            result /= f64::powi(10.0, -diff);
            exponent = -307;
        }
        result /= f64::powi(10.0, -exponent);
    }

    // Apply sign.
    if is_negative {
        result = -result;
    }

    // We shouldn't return `NaN` after a successful parsing.
    debug_assert!(!result.is_nan());
    Some(result)
}

fn f64_to_string<'gc>(n: f64, activation: &mut Activation<'_, 'gc>) -> AvmString<'gc> {
    if !n.is_finite() {
        return if n.is_nan() {
            istr!("NaN")
        } else if n.is_sign_positive() {
            istr!("Infinity")
        } else {
            istr!("-Infinity")
        };
    }

    if n == 0.0 {
        istr!("0")
    } else {
        AvmString::new_utf8(activation.gc(), f64_to_string_finite_nonzero(n))
    }
}

fn f64_to_string_finite_nonzero(n: f64) -> String {
    let (sign, n) = if n.is_sign_negative() {
        ("-", -n)
    } else {
        ("", n)
    };

    if n >= 0.000001 && n < 1e+21 {
        // No exponent.
        return format!("{sign}{n}");
    }

    // TODO Subnormal values have wrong representations.

    let sci = format!("{n:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap();

    let mut mantissa = mantissa.to_string();
    let exp: i32 = exp.parse().unwrap();

    if exp > 0 {
        if [0x7fe0000000000000u64, 0x7fd0000000000000u64].contains(&n.to_bits()) {
            // These two values look like a weird bug in Flash,
            // values around them are fine.
            return format!("{sign}1e+308");
        }

        // Flash shows large numbers with smaller precision for some reason.
        mantissa.truncate(16);
    }

    format!(
        "{sign}{mantissa}e{}{}",
        if exp < 0 { "-" } else { "+" },
        exp.abs()
    )
}

/// Retrieve a default value as an AVM2 `Value`.
pub fn abc_default_value<'gc>(
    translation_unit: TranslationUnit<'gc>,
    default: AbcDefaultValue,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    match default {
        AbcDefaultValue::Int(i) => translation_unit.pool_int(activation, i).map(|v| v.into()),
        AbcDefaultValue::Uint(u) => translation_unit.pool_uint(activation, u).map(|v| v.into()),
        AbcDefaultValue::Double(d) => translation_unit
            .pool_double(activation, d)
            .map(|v| v.into()),
        AbcDefaultValue::String(s) => translation_unit
            .pool_string(s, activation)
            .map(|v| v.into()),
        AbcDefaultValue::True => Ok(true.into()),
        AbcDefaultValue::False => Ok(false.into()),
        AbcDefaultValue::Null => Ok(Value::Null),
        AbcDefaultValue::Undefined => Ok(Value::Undefined),
        AbcDefaultValue::Namespace(ns)
        | AbcDefaultValue::Package(ns)
        | AbcDefaultValue::PackageInternal(ns)
        | AbcDefaultValue::Protected(ns)
        | AbcDefaultValue::Explicit(ns)
        | AbcDefaultValue::StaticProtected(ns)
        | AbcDefaultValue::Private(ns) => {
            let ns = translation_unit.pool_namespace(activation, ns)?;
            Ok(NamespaceObject::from_namespace(activation, ns).into())
        }
    }
}

/// Given an `f64`, return an `i32` value that losslessly represents it, or
/// `None` if there is no such `i32` value.
fn try_promote_f64(value: f64) -> Option<i32> {
    let i = value as i32;
    if value.to_bits() == (i as f64).to_bits() {
        Some(i)
    } else {
        None
    }
}

impl<'gc> Value<'gc> {
    /// Do the best effort of converting the [`usize`] value to [`Value`].
    ///
    /// This is lossless on 32-bit architectures and for values less or equal to
    /// 2^53. For values greater than that, it will return a value equivalent to
    /// the closest integer representable as IEEE 754 64-bit.
    #[inline(always)]
    pub fn from_usize_lossy(value: usize) -> Self {
        if let Some(value) = value.to_i32() {
            Value::Integer(value)
        } else {
            Value::Number(value as f64)
        }
    }

    /// Normalize this value to an equivalent, normal value.
    ///
    /// It should be fine to call this method whenever, it does not change
    /// semantics, but has an effect on performance only.
    ///
    /// Flash Player does this normalization on every atom instantiation,
    /// but for Ruffle it's too inefficient (we aren't doing any allocs).
    /// However, there are some observable behaviors that result from it, and
    /// that's why this method is provided in order to cover such cases.
    ///
    /// The rule of thumb is to normalize the value before differentiating
    /// between a [`Value::Number`] and [`Value::Integer`]. If there's no need
    /// to differentiate between those variants, no normalization is needed.
    pub fn normalize(self) -> Self {
        match self {
            Value::Number(n) => {
                if let Some(i) = try_promote_f64(n).filter(|i| fits_in_value_integer_i32(*i)) {
                    Value::Integer(i)
                } else {
                    self
                }
            }
            Value::Integer(i) => {
                if !fits_in_value_integer_i32(i) {
                    Value::Number(i as f64)
                } else {
                    self
                }
            }
            _ => self,
        }
    }

    /// If this `Value` is a `Value::Number` that can be losslessly represented
    /// as a `Value::Integer`, return that `Value::Integer`. Otherwise return
    /// the original value.
    pub fn try_promote_number(self) -> Self {
        match self {
            Value::Number(n) if let Some(i) = try_promote_f64(n) => Value::Integer(i),
            _ => self,
        }
    }

    /// Get the numerical portion of the value, if it exists.
    ///
    /// This function performs no numerical coercion, nor are any methods called.
    /// If the value is not numeric, None is returned.
    pub fn try_as_f64(&self) -> Option<f64> {
        Some(match self {
            Value::Number(num) => *num,
            Value::Integer(num) => *num as f64,
            _ => return None,
        })
    }

    /// Get the numerical portion of the value, if it exists.
    ///
    /// This function performs no numerical coercion, nor are any methods called.
    /// If the value is not numeric, this function will panic.
    pub fn as_f64(&self) -> f64 {
        self.try_as_f64().expect("Expected Number or Integer")
    }

    /// Like `as_f64`, but for `i32`
    pub fn as_i32(&self) -> i32 {
        match self {
            Value::Number(num) => f64_to_wrapping_i32(*num),
            Value::Integer(num) => *num,
            _ => panic!("Expected Number or Integer"),
        }
    }

    /// Like `as_f64`, but for `u32`
    pub fn as_u32(&self) -> u32 {
        match self {
            Value::Number(num) => f64_to_wrapping_u32(*num),
            Value::Integer(num) => *num as u32,
            _ => panic!("Expected Number or Integer"),
        }
    }

    // If the current value represents an index (a unsigned integer less than u32::MAX),
    // then return that value. Returns None otherwise.
    pub fn try_as_index(&self) -> Option<ArrayIndex> {
        match self {
            Value::Integer(num) => ArrayIndex::from_i32(*num),
            Value::Number(num) => ArrayIndex::from_f64(*num),
            _ => None,
        }
    }

    /// Yields `true` if the given value is an unboxed primitive value.
    ///
    /// Note: Boxed primitive values are not considered primitive - it is
    /// expected that their `toString`/`valueOf` handlers have already had a
    /// chance to unbox the primitive contained within.
    pub fn is_primitive(&self) -> bool {
        !matches!(self, Value::Object(_))
    }

    /// Coerce the value to a boolean.
    ///
    /// Boolean coercion happens according to the rules specified in the ES4
    /// draft proposals, which appear to be identical to ECMA-262 Edition 3.
    pub fn coerce_to_boolean(&self) -> bool {
        match self {
            Value::Undefined | Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(f) => !f.is_nan() && *f != 0.0,
            Value::Integer(i) => *i != 0,
            Value::String(s) => !s.is_empty(),
            Value::Object(_) => true,
        }
    }

    /// Coerce the value to a primitive.
    ///
    /// This function is guaranteed to return either a primitive value, or a
    /// `TypeError`.
    ///
    /// The `Hint` parameter selects if the coercion prefers `toString` or
    /// `valueOf`. If the preferred function is not available, its opposite
    /// will be called. If neither function successfully generates a primitive,
    /// a `TypeError` will be raised.
    ///
    /// Primitive conversions occur according to ECMA-262 3rd Edition's
    /// ToPrimitive algorithm which appears to match AVM2.
    pub fn coerce_to_primitive(
        &self,
        hint: Option<Hint>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let hint = hint.unwrap_or_else(|| match self {
            Value::Object(o) => o.default_hint(),
            _ => Hint::Number,
        });

        match self {
            Value::Object(_) if hint == Hint::String => {
                let prim = self.call_public_property(
                    istr!("toString"),
                    FunctionArgs::empty(),
                    activation,
                )?;
                if prim.is_primitive() {
                    return Ok(prim);
                }

                let prim =
                    self.call_public_property(istr!("valueOf"), FunctionArgs::empty(), activation)?;
                if prim.is_primitive() {
                    return Ok(prim);
                }

                Err(make_error_1050(activation, *self))
            }
            Value::Object(_) if hint == Hint::Number => {
                let prim =
                    self.call_public_property(istr!("valueOf"), FunctionArgs::empty(), activation)?;
                if prim.is_primitive() {
                    return Ok(prim);
                }

                let prim = self.call_public_property(
                    istr!("toString"),
                    FunctionArgs::empty(),
                    activation,
                )?;
                if prim.is_primitive() {
                    return Ok(prim);
                }

                Err(make_error_1050(activation, *self))
            }
            _ => Ok(*self),
        }
    }

    /// Coerce the value to a floating-point number.
    ///
    /// This function returns the resulting floating-point directly; or a
    /// TypeError if the value is an `Object` that cannot be converted to a
    /// primitive value.
    ///
    /// Numerical conversions occur according to ECMA-262 3rd Edition's
    /// ToNumber algorithm which appears to match AVM2.
    ///
    /// This function can be very hot in physics code, so we inline a fast-path
    /// for `Value::Number` and `Value::Integer`, and fall back to a non-inlined
    /// slow-path handling the rest of the cases if necessary.
    pub fn coerce_to_number(
        &self,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<f64, Error<'gc>> {
        // Full coerce-to-number implementation. This is the slow-path.
        #[inline(never)]
        fn coerce_to_number_slow<'gc>(
            value: &Value<'gc>,
            activation: &mut Activation<'_, 'gc>,
        ) -> Result<f64, Error<'gc>> {
            Ok(match value {
                Value::Undefined => f64::NAN,
                Value::Null => 0.0,
                Value::Bool(true) => 1.0,
                Value::Bool(false) => 0.0,
                Value::Integer(_) | Value::Number(_) => unreachable!("Handled by fast path"),
                Value::String(s) => {
                    let swf_version = activation.context.root_swf.version();
                    string_to_f64(s, swf_version, true).unwrap_or_else(|| string_to_int(s, 0, true))
                }
                Value::Object(_) => value
                    .coerce_to_primitive(Some(Hint::Number), activation)?
                    .coerce_to_number(activation)?,
            })
        }

        match self {
            Value::Number(n) => Ok(*n),
            Value::Integer(i) => Ok(*i as f64),
            _ => {
                // Fall back to slow path
                coerce_to_number_slow(self, activation)
            }
        }
    }

    /// Coerce the value to a 32-bit unsigned integer.
    ///
    /// This function returns the resulting u32 directly; or a TypeError if the
    /// value is an `Object` that cannot be converted to a primitive value.
    ///
    /// Numerical conversions occur according to ECMA-262 3rd Edition's
    /// ToUint32 algorithm which appears to match AVM2.
    ///
    /// This function can be very hot, so we inline a fast-path for
    /// `Value::Integer` and fall back to a non-inlined slow path handling the
    /// rest of the cases if necessary.
    #[inline]
    pub fn coerce_to_u32(&self, activation: &mut Activation<'_, 'gc>) -> Result<u32, Error<'gc>> {
        // Full coerce-to-u32 implementation. This is the slow-path.
        #[inline(never)]
        fn coerce_to_u32_slow<'gc>(
            value: &Value<'gc>,
            activation: &mut Activation<'_, 'gc>,
        ) -> Result<u32, Error<'gc>> {
            Ok(match value {
                Value::Integer(_) => unreachable!("Handled by fast path"),
                Value::Number(n) => f64_to_wrapping_u32(*n),
                Value::Bool(b) => *b as u32,
                Value::Undefined | Value::Null => 0,
                Value::String(_) | Value::Object(_) => {
                    f64_to_wrapping_u32(value.coerce_to_number(activation)?)
                }
            })
        }

        match self {
            Value::Integer(i) => Ok(*i as u32),
            _ => {
                // Fall back to slow path
                coerce_to_u32_slow(self, activation)
            }
        }
    }

    /// Coerce the value to a 32-bit signed integer.
    ///
    /// This function returns the resulting i32 directly; or a TypeError if the
    /// value is an `Object` that cannot be converted to a primitive value.
    ///
    /// Numerical conversions occur according to ECMA-262 3rd Edition's
    /// ToInt32 algorithm which appears to match AVM2.
    ///
    /// This function can be very hot, so we inline a fast-path for
    /// `Value::Integer` and fall back to a non-inlined slow path handling the
    /// rest of the cases if necessary.
    #[inline]
    pub fn coerce_to_i32(&self, activation: &mut Activation<'_, 'gc>) -> Result<i32, Error<'gc>> {
        // Full coerce-to-i32 implementation. This is the slow-path.
        #[inline(never)]
        fn coerce_to_i32_slow<'gc>(
            value: &Value<'gc>,
            activation: &mut Activation<'_, 'gc>,
        ) -> Result<i32, Error<'gc>> {
            Ok(match value {
                Value::Integer(_) => unreachable!("Handled by fast path"),
                Value::Number(n) => f64_to_wrapping_i32(*n),
                Value::Bool(b) => *b as i32,
                Value::Undefined | Value::Null => 0,
                Value::String(_) | Value::Object(_) => {
                    f64_to_wrapping_i32(value.coerce_to_number(activation)?)
                }
            })
        }

        match self {
            Value::Integer(i) => Ok(*i),
            _ => {
                // Fall back to slow path
                coerce_to_i32_slow(self, activation)
            }
        }
    }

    /// Coerce the value to a String.
    ///
    /// This function returns the resulting String directly; or a TypeError if
    /// the value is an `Object` that cannot be converted to a primitive value.
    ///
    /// String conversions generally occur according to ECMA-262 3rd Edition's
    /// ToString algorithm. The conversion of numbers to strings appears to be
    /// somewhat underspecified; there are several formatting modes which
    /// change at specific digit count cutoffs, but the spec allows
    /// implementations to limit how much precision is displayed on coerced
    /// numbers, even if that precision would result in rounding the whole part
    /// of the number. (This is confusingly expressed in ECMA-262.)
    ///
    /// TODO: The cutoffs change based on SWF/ABC version. Targeting FP10.3 in
    /// Animate CC 2020 significantly reduces them (towards zero).
    pub fn coerce_to_string<'a>(
        &'a self,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<AvmString<'gc>, Error<'gc>> {
        Ok(match self {
            Value::Undefined => istr!("undefined"),
            Value::Null => istr!("null"),
            Value::Bool(true) => istr!("true"),
            Value::Bool(false) => istr!("false"),
            Value::Number(n) => f64_to_string(*n, activation),
            Value::Integer(i) => {
                if *i >= 0 && *i < 10 {
                    activation.strings().ascii_char(b'0' + *i as u8)
                } else {
                    AvmString::new_utf8(activation.gc(), i.to_string())
                }
            }
            Value::String(s) => *s,
            Value::Object(_) => self
                .coerce_to_primitive(Some(Hint::String), activation)?
                .coerce_to_string(activation)?,
        })
    }

    /// Coerce the value to a literal value / debug string.
    ///
    /// This matches the string formatting that appears to be in use in "debug"
    /// contexts, where strings themselves also get quoted. Such contexts would
    /// include things like `valueOf`/`toString` on classes that expose their
    /// properties as part of the string.
    pub fn as_debug_string(
        &self,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<String, Error<'gc>> {
        Ok(match self {
            Value::String(s) => format!("\"{s}\""),
            Value::Object(obj) => {
                // Flash prints the class name (ignoring the toString() impl on the object),
                // followed by something that looks like an address (it varies between executions).
                // For now, we just set the "address" to all zeroes, on the off chance that some
                // application is trying to parse the error message.
                format!(
                    "{}@00000000000",
                    obj.instance_of_class_name(activation.gc())
                )
            }
            _ => self.coerce_to_string(activation)?.to_string(),
        })
    }

    #[inline(always)]
    pub fn null_check(
        &self,
        activation: &mut Activation<'_, 'gc>,
        name: Option<&Multiname<'gc>>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        if matches!(self, Value::Null | Value::Undefined) {
            return Err(error::make_null_or_undefined_error(activation, *self, name));
        }

        Ok(*self)
    }

    #[inline(always)]
    pub fn as_object(&self) -> Option<Object<'gc>> {
        match self {
            Value::Object(o) => Some(*o),
            _ => None,
        }
    }

    /// Retrieve a property by Multiname lookup.
    ///
    /// This corresponds directly to the AVM2 operation `getproperty`, with the
    /// exception that it does not special-case object lookups on dictionary
    /// structured objects.
    ///
    /// This method will panic if called on null or undefined.
    pub fn get_property(
        &self,
        multiname: &Multiname<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let vtable = self.vtable(activation);

        match vtable.get_trait(multiname) {
            Some(Property::Slot { slot_id } | Property::ConstSlot { slot_id }) => {
                // Only objects can have slots
                let object = self.as_object().unwrap();

                Ok(object.get_slot(slot_id))
            }
            Some(Property::Method { disp_id }) => {
                if let Some(object) = self.as_object() {
                    // avmplus has a special case for XML and XMLList objects, so we need one as well
                    // https://github.com/adobe/avmplus/blob/858d034a3bd3a54d9b70909386435cf4aec81d21/core/Toplevel.cpp#L629-L634
                    if (object.as_xml_object().is_some() || object.as_xml_list_object().is_some())
                        && multiname.contains_public_unnamed_namespace()
                    {
                        return object.get_property_local(multiname, activation);
                    }
                }

                let bound_method =
                    vtable.get_or_init_bound_method(activation.context, *self, disp_id);

                Ok(bound_method.into())
            }
            Some(Property::Virtual { get: Some(get), .. }) => {
                self.call_method_with_args(get, FunctionArgs::empty(), activation)
            }
            Some(Property::Virtual { get: None, .. }) => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::ReadFromWriteOnly,
                    multiname,
                    instance_class,
                ))
            }
            None => {
                if let Some(object) = self.as_object() {
                    object.get_property_local(multiname, activation)
                } else {
                    let instance_class = self.instance_class(activation);
                    let proto = self.proto(activation);

                    let dynamic_lookup = crate::avm2::object::get_dynamic_property(
                        activation,
                        multiname,
                        None, // primitives have no local values
                        proto,
                        instance_class,
                    )?;

                    if let Some(value) = dynamic_lookup {
                        Ok(value)
                    } else {
                        // Primitives are sealed
                        Err(error::make_reference_error(
                            activation,
                            error::ReferenceErrorCode::InvalidRead,
                            multiname,
                            instance_class,
                        ))
                    }
                }
            }
        }
    }

    /// Same as get_property, but constructs a public Multiname for you.
    pub fn get_public_property(
        &self,
        name: impl Into<AvmString<'gc>>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.get_property(
            &Multiname::new(activation.avm2().find_public_namespace(), name),
            activation,
        )
    }

    /// Set a property by Multiname lookup.
    ///
    /// This corresponds directly with the AVM2 operation `setproperty`, with
    /// the exception that it does not special-case object lookups on
    /// dictionary structured objects.
    ///
    /// This method will panic if called on null or undefined.
    pub fn set_property(
        &self,
        multiname: &Multiname<'gc>,
        value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        let vtable = self.vtable(activation);

        match vtable.get_trait(multiname) {
            Some(Property::Slot { slot_id }) => {
                // Only objects can have slots
                let object = self.as_object().unwrap();

                object.set_slot(slot_id, value, activation)
            }
            Some(Property::Method { .. }) => {
                if let Some(object) = self.as_object() {
                    // Similar to the get_property special case for XML/XMLList.
                    if (object.as_xml_object().is_some() || object.as_xml_list_object().is_some())
                        && multiname.contains_public_unnamed_namespace()
                    {
                        return object.set_property_local(multiname, value, activation);
                    }
                }

                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::AssignToMethod,
                    multiname,
                    instance_class,
                ))
            }
            Some(Property::Virtual { set: Some(set), .. }) => {
                self.call_method(set, &[value], activation).map(|_| ())
            }
            Some(Property::ConstSlot { .. } | Property::Virtual { set: None, .. }) => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::WriteToReadOnly,
                    multiname,
                    instance_class,
                ))
            }
            None => {
                if let Some(object) = self.as_object() {
                    object.set_property_local(multiname, value, activation)
                } else {
                    let instance_class = self.instance_class(activation);

                    // Primitive classes are sealed
                    Err(error::make_reference_error(
                        activation,
                        error::ReferenceErrorCode::InvalidWrite,
                        multiname,
                        instance_class,
                    ))
                }
            }
        }
    }

    /// Same as set_property, but constructs a public Multiname for you.
    pub fn set_public_property(
        &self,
        name: AvmString<'gc>,
        value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        let name = Multiname::new(activation.avm2().namespaces.public_vm_internal(), name);
        self.set_property(&name, value, activation)
    }

    /// Initialize a property by Multiname lookup.
    ///
    /// This corresponds directly with the AVM2 operation `initproperty`.
    ///
    /// This method will panic if called on null or undefined.
    pub fn init_property(
        &self,
        multiname: &Multiname<'gc>,
        value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        let vtable = self.vtable(activation);

        match vtable.get_trait(multiname) {
            Some(Property::Slot { slot_id } | Property::ConstSlot { slot_id }) => {
                // Only objects can have slots
                let object = self.as_object().unwrap();

                object.set_slot(slot_id, value, activation)
            }
            Some(Property::Method { .. }) => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::AssignToMethod,
                    multiname,
                    instance_class,
                ))
            }
            Some(Property::Virtual { set: Some(set), .. }) => {
                self.call_method(set, &[value], activation).map(|_| ())
            }
            Some(Property::Virtual { set: None, .. }) => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::WriteToReadOnly,
                    multiname,
                    instance_class,
                ))
            }
            None => {
                if let Some(object) = self.as_object() {
                    object.set_property_local(multiname, value, activation)
                } else {
                    let instance_class = self.instance_class(activation);

                    // Primitive classes are sealed
                    Err(error::make_reference_error(
                        activation,
                        error::ReferenceErrorCode::InvalidWrite,
                        multiname,
                        instance_class,
                    ))
                }
            }
        }
    }

    /// Call a named property on the object.
    ///
    /// This corresponds directly to the `callproperty` operation in AVM2.
    ///
    /// This method will panic if called on null or undefined.
    pub fn call_property(
        &self,
        multiname: &Multiname<'gc>,
        arguments: FunctionArgs<'_, 'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let vtable = self.vtable(activation);

        match vtable.get_trait(multiname) {
            Some(Property::Slot { slot_id } | Property::ConstSlot { slot_id }) => {
                // Only objects can have slots
                let object = self.as_object().unwrap();

                let func = object.get_slot(slot_id);
                func.call(activation, *self, arguments)
            }
            Some(Property::Method { disp_id }) => {
                self.call_method_with_args(disp_id, arguments, activation)
            }
            Some(Property::Virtual { get: Some(get), .. }) => {
                let obj = self.call_method_with_args(get, FunctionArgs::empty(), activation)?;

                obj.call(activation, *self, arguments)
            }
            Some(Property::Virtual { get: None, .. }) => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::ReadFromWriteOnly,
                    multiname,
                    instance_class,
                ))
            }
            None => {
                if let Some(object) = self.as_object() {
                    object.call_property_local(multiname, arguments, activation)
                } else {
                    let instance_class = self.instance_class(activation);
                    let proto = self.proto(activation);

                    let dynamic_lookup = crate::avm2::object::get_dynamic_property(
                        activation,
                        multiname,
                        None, // primitives have no local values
                        proto,
                        instance_class,
                    )?;

                    if let Some(value) = dynamic_lookup {
                        value.call(activation, *self, arguments)
                    } else {
                        Err(make_error_1006(activation))
                    }
                }
            }
        }
    }

    /// Same as call_property, but constructs a public Multiname for you.
    pub fn call_public_property(
        &self,
        name: AvmString<'gc>,
        arguments: FunctionArgs<'_, 'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.call_property(
            &Multiname::new(activation.avm2().find_public_namespace(), name),
            arguments,
            activation,
        )
    }

    /// Call a method by its index.
    ///
    /// This directly corresponds with the AVM2 operation `callmethod`.
    ///
    /// This method will panic if called on null or undefined.
    pub fn call_method(
        &self,
        id: usize,
        arguments: &[Value<'gc>],
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.call_method_with_args(id, FunctionArgs::from_slice(arguments), activation)
    }

    pub fn call_method_with_args(
        &self,
        id: usize,
        arguments: FunctionArgs<'_, 'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let vtable = self.vtable(activation);

        let full_method = vtable.get_full_method(id).expect("Method should exist");

        // Execute immediately if this method doesn't require binding
        if !full_method.method.needs_arguments_object() {
            return exec(
                full_method.method,
                full_method.scope(),
                *self,
                full_method.super_class_obj,
                arguments,
                activation,
                None,
            );
        }

        // Slow path: This method requires an `arguments` object, which means
        // we need to allocate a `FunctionObject`.

        let bound_method = vtable.get_or_init_bound_method(activation.context, *self, id);

        bound_method.call(activation, *self, arguments)
    }

    /// Delete a named property from the value.
    ///
    /// Returns false if the property cannot be deleted.
    ///
    /// This method will return unexpected results if called on null or undefined!
    /// The value should be `null_check`ed before calling this method on it!
    pub fn delete_property(
        &self,
        activation: &mut Activation<'_, 'gc>,
        multiname: &Multiname<'gc>,
    ) -> Result<bool, Error<'gc>> {
        match self {
            Value::Object(object) => {
                match object.vtable().get_trait(multiname) {
                    None => {
                        if object.instance_class().is_sealed() {
                            Ok(false)
                        } else {
                            object.delete_property_local(activation, multiname)
                        }
                    }
                    _ => {
                        // Similar to the get_property special case for XML/XMLList.
                        if (object.as_xml_object().is_some()
                            || object.as_xml_list_object().is_some())
                            && multiname.contains_public_unnamed_namespace()
                        {
                            return object.delete_property_local(activation, multiname);
                        }

                        Ok(false)
                    }
                }
            }
            _ => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::InvalidDelete,
                    multiname,
                    instance_class,
                ))
            }
        }
    }

    pub fn construct_prop(
        &self,
        activation: &mut Activation<'_, 'gc>,
        multiname: &Multiname<'gc>,
        arguments: FunctionArgs<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let vtable = self.vtable(activation);

        match vtable.get_trait(multiname) {
            Some(Property::Slot { slot_id } | Property::ConstSlot { slot_id }) => {
                // Only objects can have slots
                let object = self.as_object().unwrap();

                let value = object.get_slot(slot_id);

                // If the value is a `Function` or `Class`, it's constructible
                let is_constructible = value.as_object().is_some_and(|o| {
                    o.as_class_object().is_some() || o.as_function_object().is_some()
                });

                // This check might seem redundant, as `Value::construct` will
                // throw an error anyway if the value isn't constructible.
                // However, in avmplus, attempting to construct a
                // non-constructible value using `constructprop` in interpreter
                // mode in SWFv9/v10 throws a different error, error #1115 (see
                // below). So here, we have to manually check for
                // `Function`/`Class` and throw error 1115 or 1007 (depending on
                // the SWF version) if the value is neither of them.
                if is_constructible {
                    value.construct(activation, arguments)
                } else {
                    // Error 1115 is only thrown in SWFv9/v10 in interpreter-mode code
                    if activation.context.root_swf.version() < 11 && activation.is_interpreter() {
                        Err(make_error_1115(activation, "value"))
                    } else {
                        Err(make_error_1007(activation))
                    }
                }
            }
            Some(Property::Method { disp_id }) => {
                // Attempting to `construct_prop` a method always throws error 1064

                let method = vtable.get_method(disp_id).expect("Method should exist");
                Err(make_error_1064(activation, method))
            }
            Some(Property::Virtual { get: Some(get), .. }) => {
                let value = self.call_method_with_args(get, FunctionArgs::empty(), activation)?;

                value.construct(activation, arguments)
            }
            Some(Property::Virtual { get: None, .. }) => {
                let instance_class = self.instance_class(activation);

                Err(error::make_reference_error(
                    activation,
                    error::ReferenceErrorCode::ReadFromWriteOnly,
                    multiname,
                    instance_class,
                ))
            }
            None => {
                let value = if let Some(object) = self.as_object() {
                    object.get_property_local(multiname, activation)?
                } else {
                    // Unlike `Value::get_property`, error messages report that
                    // the read failed on the `Object` class, not the
                    // `instance_class` of this `Value`.
                    let object_class = activation.avm2().class_defs().object;
                    let proto = self.proto(activation);

                    let dynamic_lookup = crate::avm2::object::get_dynamic_property(
                        activation,
                        multiname,
                        None,
                        proto,
                        object_class,
                    )?;

                    dynamic_lookup.unwrap_or(Value::Undefined)
                };

                value.construct(activation, arguments)
            }
        }
    }

    /// Returns true if the value has one or more traits of a given name.
    ///
    /// This method will panic if called on null or undefined.
    pub fn has_trait(&self, activation: &mut Activation<'_, 'gc>, name: &Multiname<'gc>) -> bool {
        self.vtable(activation).has_trait(name)
    }

    /// Returns true if the value has one or more traits of a given name.
    ///
    /// This method will panic if called on null or undefined.
    pub fn has_own_property(
        &self,
        activation: &mut Activation<'_, 'gc>,
        name: &Multiname<'gc>,
    ) -> bool {
        match self {
            Value::Object(object) => object.has_own_property(name),
            _ => self.vtable(activation).has_trait(name),
        }
    }

    pub fn has_public_property(
        self,
        name: AvmString<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> bool {
        let name = Multiname::new(activation.avm2().find_public_namespace(), name);

        if let Some(object) = self.as_object()
            && object.has_own_property(&name)
        {
            return true;
        }

        if let Some(proto) = self.proto(activation) {
            proto.has_property(&name)
        } else {
            false
        }
    }

    /// Unwrap the value's object, if present, and report an error
    /// if the value is not a callable object (class or function). Otherwise,
    /// call the ClassObject or FunctionObject.
    ///
    /// The `name` parameter allows inclusion of the name used to look up the
    /// callable in the resulting error, if provided.
    pub fn call(
        &self,
        activation: &mut Activation<'_, 'gc>,
        receiver: Value<'gc>,
        args: FunctionArgs<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        match self {
            Value::Object(o) if let Some(class_object) = o.as_class_object() => {
                class_object.call(activation, args)
            }
            Value::Object(o) if let Some(function_object) = o.as_function_object() => {
                function_object.call(activation, receiver, args)
            }
            _ => Err(make_error_1006(activation)),
        }
    }

    pub fn construct(
        &self,
        activation: &mut Activation<'_, 'gc>,
        args: FunctionArgs<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        match self {
            Value::Object(o) if let Some(class_object) = o.as_class_object() => {
                class_object.construct_with_args(activation, args)
            }
            Value::Object(o) if let Some(function_object) = o.as_function_object() => {
                function_object.construct(activation, args).map(Into::into)
            }
            _ => Err(make_error_1007(activation)),
        }
    }

    /// Coerce the value to another value by type name.
    ///
    /// This function implements a handful of coercion rules that appear to be
    /// in use when parameters are typechecked. `op_coerce` appears to use
    /// these as well. If `class` is the class corresponding to a primitive
    /// type, then this function will coerce the given value to that type.
    ///
    /// If the type is not coercible to the given type, an error is thrown.
    pub fn coerce_to_type(
        &self,
        activation: &mut Activation<'_, 'gc>,
        class: Class<'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        if class.is_builtin_int() {
            return Ok(self.coerce_to_i32(activation)?.into());
        }

        if class.is_builtin_uint() {
            return Ok(self.coerce_to_u32(activation)?.into());
        }

        if class.is_builtin_number() {
            return Ok(self.coerce_to_number(activation)?.into());
        }

        if class.is_builtin_boolean() {
            return Ok(self.coerce_to_boolean().into());
        }

        if matches!(self, Value::Undefined) || matches!(self, Value::Null) {
            if class.is_builtin_void() {
                return Ok(Value::Undefined);
            }
            return Ok(Value::Null);
        }

        if class.is_builtin_string() {
            return Ok(self.coerce_to_string(activation)?.into());
        }

        if class.is_builtin_object() {
            return Ok(*self);
        }

        if let Some(object) = self.as_object()
            && object.is_of_type(class)
        {
            return Ok(*self);
        }

        Err(make_error_1034(activation, *self, class))
    }

    /// Determine if this value is any kind of number.
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_) | Value::Integer(_))
    }

    /// Determine if this value is a number representable as a u32 without loss
    /// of precision.
    pub fn is_u32(&self) -> bool {
        match self {
            Value::Number(n) => *n == (*n as u32 as f64),
            Value::Integer(i) => *i >= 0,
            _ => false,
        }
    }

    /// Determine if this value is a number representable as an i32 without
    /// loss of precision.
    pub fn is_i32(&self) -> bool {
        match self {
            Value::Number(n) => *n == (*n as i32 as f64),
            Value::Integer(_) => true,
            _ => false,
        }
    }

    /// Determine if this value is of a given type.
    ///
    /// This implements a particularly unusual rule: primitive numeric values
    /// considered instances of all numeric types that can represent them. For
    /// example, 5 is simultaneously an instance of `int`, `uint`, and
    /// `Number`.
    pub fn is_of_type(&self, type_class: Class<'gc>) -> bool {
        if type_class.is_builtin_number() {
            return self.is_number();
        }
        if type_class.is_builtin_uint() {
            return self.is_u32();
        }
        if type_class.is_builtin_int() {
            return self.is_i32();
        }

        if type_class.is_builtin_void() {
            return matches!(self, Value::Undefined);
        }

        if type_class.is_builtin_boolean() {
            return matches!(self, Value::Bool(_));
        }

        if type_class.is_builtin_string() {
            return matches!(self, Value::String(_));
        }

        if type_class.is_builtin_object() {
            return !matches!(self, Value::Undefined | Value::Null);
        }

        if let Some(o) = self.as_object() {
            o.is_of_type(type_class)
        } else {
            false
        }
    }

    /// Get the vtable associated with this value.
    ///
    /// This function will panic if called on null or undefined.
    #[inline]
    pub fn vtable(&self, activation: &mut Activation<'_, 'gc>) -> VTable<'gc> {
        let classes = activation.avm2().classes();

        match self {
            Value::Bool(_) => classes.boolean.instance_vtable(),
            Value::Number(_) | Value::Integer(_) => classes.number.instance_vtable(),
            Value::String(_) => classes.string.instance_vtable(),
            Value::Object(obj) => obj.vtable(),

            Value::Undefined | Value::Null => {
                unreachable!("Should not have Undefined or Null in `vtable`")
            }
        }
    }

    /// Get the class that this Value is of.
    ///
    /// This function will panic if called on null or undefined.
    #[inline]
    pub fn instance_class(&self, activation: &mut Activation<'_, 'gc>) -> Class<'gc> {
        let class_defs = activation.avm2().class_defs();

        match self {
            Value::Bool(_) => class_defs.boolean,
            Value::Number(_) | Value::Integer(_) => class_defs.number,
            Value::String(_) => class_defs.string,
            Value::Object(obj) => obj.instance_class(),

            Value::Undefined | Value::Null => {
                unreachable!("Should not have Undefined or Null in `instance_class`")
            }
        }
    }

    /// Get the prototype object corresponding to this Value's type.
    ///
    /// This function will panic if called on null or undefined.
    #[inline]
    pub fn proto(&self, activation: &mut Activation<'_, 'gc>) -> Option<Object<'gc>> {
        let classes = activation.avm2().classes();

        match self {
            Value::Bool(_) => Some(classes.boolean.prototype()),
            Value::Number(_) | Value::Integer(_) => Some(classes.number.prototype()),
            Value::String(_) => Some(classes.string.prototype()),
            Value::Object(obj) => obj.proto(),

            Value::Undefined | Value::Null => {
                unreachable!("Should not have Undefined or Null in `proto`")
            }
        }
    }

    pub fn instance_of_class_name(&self, activation: &mut Activation<'_, 'gc>) -> AvmString<'gc> {
        self.instance_class(activation)
            .name()
            .to_qualified_name(activation.gc())
    }

    /// Determine if this value is an instance of a given type.
    ///
    /// This uses the ES3 definition of instance, which walks the prototype
    /// chain. For the ES4 definition of instance, use `is_of_type`, which uses
    /// the class object chain and accounts for interfaces.
    ///
    /// The given object should be the class object for the given type we are
    /// checking against this object. Its prototype will be extracted and
    /// searched in the prototype chain of this object.
    ///
    /// This function will panic if called on null or undefined.
    pub fn is_instance_of(
        &self,
        activation: &mut Activation<'_, 'gc>,
        class_or_function_object: Object<'gc>,
    ) -> bool {
        let type_proto = if let Some(class_object) = class_or_function_object.as_class_object() {
            Some(class_object.prototype())
        } else if let Some(function_object) = class_or_function_object.as_function_object() {
            function_object.prototype()
        } else {
            panic!("Object must be either ClassObject or FunctionObject")
        };

        if let Some(type_proto) = type_proto {
            let mut my_proto = self.proto(activation);

            while let Some(proto) = my_proto {
                if Object::ptr_eq(proto, type_proto) {
                    return true;
                }

                my_proto = proto.proto();
            }
        }

        false
    }

    /// Implements the strict-equality `===` check for AVM2.
    pub fn strict_eq(&self, other: &Value<'gc>) -> bool {
        match (self, other) {
            (Value::Undefined, Value::Undefined) => true,
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::Number(a), Value::Integer(b)) => *a == *b as f64,
            (Value::Integer(a), Value::Number(b)) => *a as f64 == *b,
            (Value::Integer(a), Value::Integer(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => {
                let self_xml = self.as_object().and_then(|obj| obj.as_xml_object());
                let other_xml = other.as_object().and_then(|obj| obj.as_xml_object());

                // Two `XML` objects are considered equal if they point to the
                // same node.
                if let (Some(self_xml), Some(other_xml)) = (self_xml, other_xml) {
                    E4XNode::ptr_eq(self_xml.node(), other_xml.node())
                } else {
                    Object::ptr_eq(*a, *b)
                }
            }
            _ => false,
        }
    }

    /// Determine if two values are abstractly equal to each other.
    ///
    /// This abstract equality algorithm is intended to match ECMA-262 3rd
    /// edition, section 11.9.3. Inequality is the direct opposite of equality,
    /// and this function always returns a boolean.
    pub fn abstract_eq(
        &self,
        other: &Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<bool, Error<'gc>> {
        // ECMA-357 extends the abstract equality algorithm with steps
        // for XML and XMLList types. Because they are objects in Ruffle we
        // have to be a bit more complicated and factor out the code into
        // a separate method.
        if let Value::Object(obj) = self {
            if let Some(xml_list_obj) = obj.as_xml_list_object() {
                return xml_list_obj.equals(other, activation);
            }

            if let Some(xml_obj) = obj.as_xml_object() {
                return xml_obj.abstract_eq(other, activation);
            }

            if let Some(self_qname) = obj.as_qname_object()
                && let Value::Object(o) = other
                && let Some(other_qname) = o.as_qname_object()
            {
                return Ok(self_qname.uri(activation.strings())
                    == other_qname.uri(activation.strings())
                    && self_qname.local_name(activation.strings())
                        == other_qname.local_name(activation.strings()));
            }

            if let Some(self_ns) = obj.as_namespace_object()
                && let Value::Object(o) = other
                && let Some(other_ns) = o.as_namespace_object()
            {
                return Ok(self_ns.namespace().as_uri(activation.strings())
                    == other_ns.namespace().as_uri(activation.strings()));
            }
        }

        if let Value::Object(obj) = other {
            if let Some(xml_list_obj) = obj.as_xml_list_object() {
                return xml_list_obj.equals(self, activation);
            }

            if let Some(xml_obj) = obj.as_xml_object() {
                return xml_obj.abstract_eq(self, activation);
            }
        }

        match (self, other) {
            (Value::Undefined, Value::Undefined) => Ok(true),
            (Value::Null, Value::Null) => Ok(true),
            (Value::Integer(a), Value::Integer(b)) => Ok(a == b),
            (Value::Number(_) | Value::Integer(_), Value::Number(_) | Value::Integer(_)) => {
                let a = self.coerce_to_number(activation)?;
                let b = other.coerce_to_number(activation)?;
                Ok(a == b)
            }
            (Value::String(a), Value::String(b)) => Ok(a == b),
            (Value::Bool(a), Value::Bool(b)) => Ok(a == b),
            (Value::Object(a), Value::Object(b)) => Ok(Object::ptr_eq(*a, *b)),
            (Value::Undefined, Value::Null) => Ok(true),
            (Value::Null, Value::Undefined) => Ok(true),
            (Value::Number(_) | Value::Integer(_), Value::String(_)) => {
                let number_other = Value::from(other.coerce_to_number(activation)?);

                self.abstract_eq(&number_other, activation)
            }
            (Value::String(_), Value::Number(_) | Value::Integer(_)) => {
                let number_self = Value::from(self.coerce_to_number(activation)?);

                number_self.abstract_eq(other, activation)
            }
            (Value::Bool(_), _) => {
                let number_self = Value::from(self.coerce_to_number(activation)?);

                number_self.abstract_eq(other, activation)
            }
            (_, Value::Bool(_)) => {
                let number_other = Value::from(other.coerce_to_number(activation)?);

                self.abstract_eq(&number_other, activation)
            }
            (Value::String(_) | Value::Number(_) | Value::Integer(_), Value::Object(_)) => {
                //TODO: Should this be `Hint::Number`, `Hint::String`, or no-hint?
                let primitive_other = other.coerce_to_primitive(Some(Hint::Number), activation)?;

                self.abstract_eq(&primitive_other, activation)
            }
            (Value::Object(_), Value::String(_) | Value::Number(_) | Value::Integer(_)) => {
                //TODO: Should this be `Hint::Number`, `Hint::String`, or no-hint?
                let primitive_self = self.coerce_to_primitive(Some(Hint::Number), activation)?;

                primitive_self.abstract_eq(other, activation)
            }
            _ => Ok(false),
        }
    }

    /// Determine if this value is abstractly less than the other.
    ///
    /// This abstract relational comparison algorithm is intended to match
    /// ECMA-262 3rd edition, section 11.8.5. It returns `true`, `false`, *or*
    /// `undefined` (to signal NaN), the latter of which we represent as `None`.
    ///
    /// This function can be very hot, so we try to inline this fast-path and
    /// fall back to a non-inlined slow-path if necessary.
    pub fn abstract_lt(
        &self,
        other: &Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Option<bool>, Error<'gc>> {
        // Full abstract-lt implementation. This is the slow-path.
        #[inline(never)]
        fn abstract_lt_slow<'gc>(
            self_value: &Value<'gc>,
            other_value: &Value<'gc>,
            activation: &mut Activation<'_, 'gc>,
        ) -> Result<Option<bool>, Error<'gc>> {
            let prim_self = self_value.coerce_to_primitive(Some(Hint::Number), activation)?;
            let prim_other = other_value.coerce_to_primitive(Some(Hint::Number), activation)?;

            if let (Value::String(s), Value::String(o)) = (&prim_self, &prim_other) {
                return Ok(Some(s.as_wstr() < o.as_wstr()));
            }

            let num_self = prim_self.coerce_to_number(activation)?;
            let num_other = prim_other.coerce_to_number(activation)?;

            if num_self.is_nan() || num_other.is_nan() {
                return Ok(None);
            }

            Ok(Some(num_self < num_other))
        }

        match (self, other) {
            (Value::Integer(a), Value::Integer(b)) => Ok(Some(a < b)),
            (Value::Integer(a), Value::Number(b)) => {
                if b.is_nan() {
                    return Ok(None);
                }

                Ok(Some((*a as f64) < *b))
            }
            (Value::Number(a), Value::Integer(b)) => {
                if a.is_nan() {
                    return Ok(None);
                }

                Ok(Some(*a < *b as f64))
            }
            (Value::Number(a), Value::Number(b)) => {
                if a.is_nan() || b.is_nan() {
                    return Ok(None);
                }

                Ok(Some(a < b))
            }
            _ => abstract_lt_slow(self, other, activation),
        }
    }
}

#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub struct ValueKey<'gc>(pub Value<'gc>);

impl PartialEq for ValueKey<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self.0, other.0) {
            (Value::Undefined, Value::Undefined) => true,
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => {
                // The behavior here is very odd in FP, see the
                // `avm2/weird_number_bound_methods` test. This behavior is
                // close enough for now.
                a.to_bits() == b.to_bits()
            }
            (Value::Integer(a), Value::Integer(b)) => a == b,
            (Value::String(a), Value::String(b)) => {
                // This actually uses pointer equality! This means that
                // "a" + "bc" and "abc" are considered different strings, since
                // the former isn't interned.
                AvmString::ptr_eq(&a, &b)
            }
            (Value::Object(a), Value::Object(b)) => Object::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for ValueKey<'_> {}

impl Hash for ValueKey<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self.0 {
            Value::Undefined => {
                state.write_u8(0);
            }
            Value::Null => {
                state.write_u8(1);
            }
            Value::Bool(b) => {
                state.write_u8(2);
                state.write_u8(b as u8);
            }
            Value::Number(n) => {
                state.write_u8(3);
                state.write_u64(n.to_bits());
            }
            Value::Integer(i) => {
                state.write_u8(4);
                state.write_i32(i);
            }
            Value::String(s) => {
                state.write_u8(5);
                state.write_usize(s.as_ptr() as usize);
            }
            Value::Object(o) => {
                state.write_u8(6);
                state.write_usize(o.as_ptr() as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_string_to_f64() {
        assert_eq!(
            string_to_f64(WStr::from_units(b"350000000000000000000"), 0, true),
            Some(3.5e20)
        );
    }

    #[test]
    fn test_string_to_f64_long_digits_large_exponent() {
        // More than 15 digits with a positive exponent takes the `BigInt`
        // path; scaling it by `i64::pow(10, exponent)` overflowed for
        // exponents >= 19, panicking in debug builds and wrapping in
        // release builds.
        assert_eq!(
            string_to_f64(WStr::from_units(b"1111111111111111e30"), 0, true),
            Some(1.111111111111111e45)
        );
        assert_eq!(
            string_to_f64(WStr::from_units(b"-1111111111111111e30"), 0, true),
            Some(-1.111111111111111e45)
        );
        // 10^18 is the largest power of ten that fits in an `i64` (exact
        // path); 10^19 is the first overflowing one (`f64` scaling path).
        assert_eq!(
            string_to_f64(WStr::from_units(b"1000000000000000e18"), 0, true),
            Some(1e33)
        );
        assert_eq!(
            string_to_f64(WStr::from_units(b"1000000000000000e19"), 0, true),
            Some(1e34)
        );
        // Past the `f64` range the result is infinity, not a wrapped value.
        assert_eq!(
            string_to_f64(WStr::from_units(b"1111111111111111e310"), 0, true),
            Some(f64::INFINITY)
        );
        // A zero mantissa stays zero even when the power of ten overflows.
        assert_eq!(
            string_to_f64(WStr::from_units(b"0000000000000000e400"), 0, true),
            Some(0.0)
        );
        // Long digits with a negative exponent and with no exponent at all.
        assert_eq!(
            string_to_f64(WStr::from_units(b"1111111111111111e-30"), 0, true),
            Some(1.111111111111111e-15)
        );
        assert_eq!(
            string_to_f64(WStr::from_units(b"12345678901234567890"), 0, true),
            Some(1.2345678901234567e19)
        );
    }
}
