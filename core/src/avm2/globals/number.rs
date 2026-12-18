//! `Number` impl

use crate::avm2::activation::Activation;
use crate::avm2::error::{make_error_1002, make_error_1003};
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2::{AvmString, Error};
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
    // Flash prints zero with an extraneous digit: `0` with a precision of 1
    // gives "0.0", a precision of 2 gives "0.00", and so on.
    if number == 0.0 {
        return format!("0.{}", "0".repeat(wanted_digits));
    }

    // Round the value to `wanted_digits` significant digits. Rust's
    // exponential formatting does this for us, and also handles the case
    // where rounding bumps the decimal exponent (e.g. 999 to 2 digits).
    let formatted = format!("{:.*e}", wanted_digits - 1, number);
    let (mantissa, exponent) = formatted
        .split_once('e')
        .expect("f64 exponential format always contains an exponent");
    let exponent: i32 = exponent
        .parse()
        .expect("f64 exponential format exponent is always an integer");
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    debug_assert_eq!(digits.len(), wanted_digits);

    if exponent >= wanted_digits as i32 {
        // Exponential notation: one digit before the decimal point, the
        // remaining significant digits after it.
        let mut result = String::from(sign);
        result.push_str(&digits[..1]);
        if wanted_digits > 1 {
            result.push('.');
            result.push_str(&digits[1..]);
        }
        result.push_str(&format!("e+{exponent}"));
        result
    } else if exponent >= 0 {
        // Fixed notation with the decimal point inside the digit string.
        let integer_digits = exponent as usize + 1;
        let mut result = String::from(sign);
        result.push_str(&digits[..integer_digits]);
        let fraction = &digits[integer_digits..];
        if !fraction.is_empty() {
            result.push('.');
            result.push_str(fraction);
        }
        result
    } else {
        // Fixed notation for small values: unlike ECMAScript's toPrecision,
        // Flash does not switch to exponential notation for negative
        // exponents, it just pads with leading zeros.
        format!("{sign}0.{}{digits}", "0".repeat((-exponent - 1) as usize))
    }
}

/// Implements `toExponential` for `int`/`uint` receivers.
///
/// Flash's integer conversion truncates the mantissa at the requested digit
/// count instead of rounding like `Number`'s version does: for example,
/// `16716550.toExponential(1)` is "1.6e+7" for an `int`, but "1.7e+7" for a
/// `Number`. Integer receivers always hold integral values, so we can
/// truncate their exact decimal representation.
fn to_exponential_truncated(number: f64, digits: usize) -> String {
    match (number, digits) {
        (0.0, 0) => "1e-15".to_owned(),
        (0.0, _) => format!("0.{}e-16", "0".repeat(digits)),
        _ if number.fract() == 0.0 && number.abs() < 1e19 => {
            let integer_digits = format!("{}", number.abs() as u64);
            let exponent = integer_digits.len() - 1;
            let mut mantissa: String = integer_digits.chars().take(digits + 1).collect();
            while mantissa.len() < digits + 1 {
                mantissa.push('0');
            }

            let mut result = String::new();
            if number < 0.0 {
                result.push('-');
            }
            result.push_str(&mantissa[..1]);
            if digits > 0 {
                result.push('.');
                result.push_str(&mantissa[1..]);
            }
            if exponent > 0 {
                result.push_str(&format!("e+{exponent}"));
            }
            result
        }
        _ => to_exponential(number, digits),
    }
}

/// Implements `Number._convert`
pub fn _convert<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    // Note: `int` receivers reach this code through `Number`'s vtable (see
    // the comment in int.as), but the value itself is still passed as a
    // `Value::Integer`, which is the only trace of the receiver's type we
    // have left here. Flash's `int`/`uint` `toExponential` truncates instead
    // of rounding, so remember which form we were given before coercing.
    let is_integer = matches!(args.get_value(0), Value::Integer(_));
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
        0 if is_integer => to_exponential_truncated(number, digits),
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

    let mut digits = vec![];
    let sign = number.signum();
    number = number.abs();

    loop {
        let digit = number % radix as f64;
        number /= radix as f64;

        const DIGIT_CHARS: [char; 36] = [
            '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f', 'g',
            'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x',
            'y', 'z',
        ];

        digits.push(*DIGIT_CHARS.get(digit as usize).unwrap());

        if number < 1.0 {
            break;
        }
    }

    if sign < 0.0 {
        digits.push('-');
    }

    let formatted: String = digits.into_iter().rev().collect();

    Ok(AvmString::new_utf8(activation.gc(), formatted))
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
