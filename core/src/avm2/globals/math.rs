//! `Math` impl

use crate::avm2::activation::Activation;
use crate::avm2::error::{make_error_1075, make_error_1076};
use crate::avm2::function::FunctionArgs;
use crate::avm2::object::Object;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2::{ClassObject, Error};

macro_rules! wrap_std {
    ($name:ident, $std:expr) => {
        pub fn $name<'gc>(
            _activation: &mut Activation<'_, 'gc>,
            _this: Value<'gc>,
            args: FunctionArgs<'_, 'gc>,
        ) -> Result<Value<'gc>, Error<'gc>> {
            let input = args.get_f64(0);
            Ok($std(input).into())
        }
    };
}

wrap_std!(abs, f64::abs);
wrap_std!(acos, f64::acos);
wrap_std!(asin, f64::asin);
wrap_std!(atan, f64::atan);
wrap_std!(ceil, f64::ceil);
wrap_std!(cos, f64::cos);
wrap_std!(exp, f64::exp);
wrap_std!(floor, f64::floor);
wrap_std!(log, f64::ln);
wrap_std!(sin, f64::sin);
wrap_std!(sqrt, f64::sqrt);
wrap_std!(tan, f64::tan);

pub fn call_handler<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Err(make_error_1075(activation))
}

pub fn math_allocator<'gc>(
    _class: ClassObject<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Object<'gc>, Error<'gc>> {
    Err(make_error_1076(activation))
}

pub fn round<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let x = args.get_f64(0);

    // Note that Flash Math.round always rounds toward infinity,
    // unlike Rust f32::round which rounds away from zero.
    let ret = (x + 0.5).floor();
    Ok(ret.into())
}

pub fn atan2<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let y = args.get_f64(0);
    let x = args.get_f64(1);

    Ok(f64::atan2(y, x).into())
}

pub fn max<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let mut cur_max = f64::NEG_INFINITY;
    for arg in args {
        let val = arg.coerce_to_number(activation)?;
        if val.is_nan() {
            return Ok(f64::NAN.into());
        } else if val.total_cmp(&cur_max).is_gt() {
            cur_max = val;
        };
    }
    Ok(cur_max.into())
}

pub fn min<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let mut cur_min = f64::INFINITY;
    for arg in args {
        let val = arg.coerce_to_number(activation)?;
        if val.is_nan() {
            return Ok(f64::NAN.into());
        } else if val.total_cmp(&cur_min).is_lt() {
            cur_min = val;
        }
    }
    Ok(cur_min.into())
}

/// Raises `base` to a whole power by squaring, the way Flash Player does.
///
/// The result is not always the one a correctly rounded `pow` gives: each multiplication
/// rounds, and content that expects the same numbers on every run (a replay, a lockstep
/// simulation) sees the difference.
fn pow_int(mut base: f64, exponent: i32) -> f64 {
    if base.is_infinite() {
        if exponent < 0 {
            return if base < 0.0 { -0.0 } else { 0.0 };
        }
        if base < 0.0 && exponent % 2 == 0 {
            return -base;
        }
        return base;
    }

    let original_base = base;
    let mut value = 1.0;
    let mut remaining = exponent.unsigned_abs();
    while remaining != 0 {
        if remaining & 1 != 0 {
            if exponent < 0 {
                value /= base;
                // The squares have overflowed before the answer underflows, so the answer
                // itself may still be a (tiny) number.
                if value == 0.0 && base != 0.0 {
                    return f64::powf(original_base, exponent.into());
                }
            } else {
                value *= base;
            }
        }
        remaining >>= 1;
        base *= base;
    }
    value
}

pub fn pow<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let mut n = args.get_f64(0);
    let p = args.get_f64(1);

    if p.is_nan() {
        return Ok(f64::NAN.into());
    }
    if p == 0.0 {
        return Ok(1.0.into());
    }

    // A whole power that fits an `int` is multiplied out.
    if p.is_finite() && p == f64::from(p as i32) {
        return Ok(pow_int(n, p as i32).into());
    }

    if p.is_infinite() {
        let magnitude = n.abs();
        if magnitude == 1.0 {
            return Ok(f64::NAN.into());
        }
        // Growing without bound when both point the same way, vanishing otherwise.
        let grows = (magnitude < 1.0) != (p > 0.0);
        return Ok(if grows { f64::INFINITY } else { 0.0 }.into());
    }

    if n.is_infinite() {
        return Ok(if p < 0.0 {
            0.0
        } else if p < 1.0 {
            f64::INFINITY
        } else {
            n
        }
        .into());
    }

    if n < 0.0 {
        if p != p.floor() {
            return Ok(f64::NAN.into());
        }
        n = -n;
        if p % 2.0 != 0.0 {
            return Ok((-f64::powf(n, p)).into());
        }
    }

    if n == 0.0 {
        return Ok(if p < 0.0 { f64::INFINITY } else { 0.0 }.into());
    }

    Ok(f64::powf(n, p).into())
}

pub fn random<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    // See https://github.com/adobe/avmplus/blob/858d034a3bd3a54d9b70909386435cf4aec81d21/core/MathUtils.cpp#L1731C24-L1731C44
    // This generated a restricted set of 'f64' values, which some SWFs implicitly rely on.
    const MAX_VAL: u32 = 0x7FFFFFFF;
    let rand = activation
        .context
        .rng
        .generate_random_number(activation.context.locale);
    Ok(((rand as f64) / (MAX_VAL as f64 + 1f64)).into())
}
