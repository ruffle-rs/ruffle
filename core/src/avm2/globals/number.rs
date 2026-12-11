//! `Number` impl

use crate::avm2::activation::Activation;
use crate::avm2::error::{make_error_1002, make_error_1003};
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2::{AvmString, Error};
use crate::string::WString;
use ruffle_macros::istr;

pub fn number_constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let number_value = args
        .get_optional(0)
        .unwrap_or(Value::Integer(0))
        .coerce_to_number(activation)?;

    Ok(number_value.into())
}

macro_rules! define_math_functions {
    ($($name:ident),* $(,)?) => {
        $(
            pub fn $name<'gc>(
                activation: &mut Activation<'_, 'gc>,
                this: Value<'gc>,
                args: FunctionArgs<'_, 'gc>,
            ) -> Result<Value<'gc>, Error<'gc>> {
                crate::avm2::globals::math::$name(activation, this, args)
            }
        )*
    };
}

define_math_functions!(
    abs, acos, asin, atan, atan2, ceil, cos, exp, floor, log, max, min, pow, random, round, sin,
    sqrt, tan
);

pub fn call_handler<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(args
        .get_optional(0)
        .unwrap_or(Value::Number(0.0))
        .coerce_to_number(activation)?
        .into())
}

fn to_exponential(number: f64, digits: usize) -> String {
    match (number, digits) {
        (0.0, 0) => "1e-15".to_owned(),
        (0.0, _) => format!("0.{}e-16", "0".repeat(digits)),
        _ => format!("{number:.digits$e}")
            .replace('e', "e+")
            .replace("e+-", "e-")
            .replace("e+0", ""),
    }
}

fn to_fixed(number: f64, digits: usize) -> String {
    format!("{0:.1$}", number + 0.0, digits)
}

fn to_precision(number: f64, wanted_digits: usize) -> String {
    let mut available_digits = number.abs().log10().floor();
    if available_digits.is_nan() || available_digits.is_infinite() {
        available_digits = 1.0;
    }

    let precision = (number * 10.0_f64.powf(wanted_digits as f64 - available_digits - 1.0)).floor()
        / 10.0_f64.powf(wanted_digits as f64 - available_digits - 1.0);

    if (wanted_digits as f64) <= available_digits {
        format!(
            "{}e{}{}",
            precision / 10.0_f64.powf(available_digits),
            if available_digits < 0.0 { "-" } else { "+" },
            available_digits.abs()
        )
    } else {
        format!("{precision}")
    }
}

/// Implements `Number._convert`
pub fn _convert<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let number = args.get_f64(0);
    let digits = args.get_i32(1);

    // mode 0: toExponential
    // mode 1: toFixed
    // mode 2: toPrecision
    let mode = args.get_i32(2);

    if !(0..=20).contains(&if mode == 2 { digits - 1 } else { digits }) {
        return Err(make_error_1002(activation));
    }

    if !number.is_finite() {
        return Ok(Value::from(number).coerce_to_string(activation)?.into());
    }

    let digits = digits as usize;
    let result = match mode {
        0 => to_exponential(number, digits),
        1 => to_fixed(number, digits),
        2 => to_precision(number, digits),
        _ => unreachable!(),
    };

    Ok(AvmString::new_utf8(activation.gc(), result).into())
}

pub fn print_with_radix<'gc>(
    activation: &mut Activation<'_, 'gc>,
    mut number: f64,
    radix: usize,
) -> Result<AvmString<'gc>, Error<'gc>> {
    if radix == 10 {
        return Value::from(number).coerce_to_string(activation);
    }

    if number.is_nan() {
        return Ok(istr!("NaN"));
    }

    if number.is_infinite() {
        if number < 0.0 {
            return Ok(istr!("-Infinity"));
        } else if number > 0.0 {
            return Ok(istr!("Infinity"));
        }
    }

    let negative = number < 0.0;
    number = number.abs();

    if number < 1.0 {
        return Ok(istr!("0"));
    }

    // Like Flash Player, compute each digit with doubles and truncate it to a
    // byte. Above 2^53 this gives digits outside the radix, and even
    // characters that aren't digits.
    // See https://github.com/adobe/avmplus/blob/858d034a3bd3a54d9b70909386435cf4aec81d21/core/MathUtils.cpp#L815-L861
    let radix = radix as f64;
    let mut value = number.floor();
    // Roughly the number of digits, plus one for the sign.
    let mut digits = Vec::with_capacity((value.log2() / radix.log2()) as usize + 2);

    while value != 0.0 {
        let mut digit = value;
        value = (value / radix).floor();
        digit -= value * radix;

        // Rust's `as` saturates, but the `(int32_t)` cast in avmplus gives
        // `i32::MIN` for out-of-range values.
        let digit_int = if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&digit) {
            digit as i32
        } else {
            i32::MIN
        };

        let offset = if digit < 10.0 { b'0' } else { b'a' - 10 };

        digits.push((digit_int as u8).wrapping_add(offset));
    }

    if negative {
        digits.push(b'-');
    }

    digits.reverse();

    Ok(AvmString::new(activation.gc(), WString::from_buf(digits)))
}

/// Implements `Number.prototype.toString`
pub fn to_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let number = this.as_f64();

    let radix = args.get_value(0).coerce_to_i32(activation)?;

    if radix < 2 || radix > 36 {
        return Err(make_error_1003(activation, radix));
    }

    Ok(print_with_radix(activation, number, radix as usize)?.into())
}

/// Implements `Number.prototype.valueOf`
pub fn value_of<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this)
}
