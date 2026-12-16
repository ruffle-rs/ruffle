//! `Date` class

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::date::{
    Date, DateField, MONTH_NAMES, WEEKDAY_NAMES, format_ampm, format_timezone, local_date,
    parse_full_date,
};
use crate::avm2::function::FunctionArgs;
use crate::avm2::object::DateObject;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::string::AvmString;
use enum_map::{EnumMap, enum_map};
use ruffle_macros::istr;

pub use crate::avm2::object::date_allocator;

enum DateAdjustment {
    Calendar,
    Time,
}

fn apply_adjustment<'gc>(
    activation: &mut Activation<'_, 'gc>,
    object: DateObject<'gc>,
    fields: EnumMap<DateField, Option<Value<'gc>>>,
    adjustment: DateAdjustment,
    utc: bool,
) -> Result<Value<'gc>, Error<'gc>> {
    // Coercion can call back into ActionScript and mutate this Date.
    // Calendar setters also coerce extra arguments through milliseconds,
    // even though those time fields are not used in the calculation.
    // EnumMap iterates in DateField declaration order.
    let mut values = EnumMap::<DateField, Option<f64>>::default();
    for (field, arg) in fields.iter() {
        if let Some(arg) = *arg {
            let value = arg.coerce_to_number(activation)?;
            if value.is_nan() {
                object.set_date(Date::INVALID);
                return Ok(f64::NAN.into());
            }
            values[field] = Some(value);
        }
    }

    let current = object.date();
    let year = values[DateField::Year];
    let month = values[DateField::Month];
    let day = values[DateField::Day];
    let hour = values[DateField::Hour];
    let minute = values[DateField::Minute];
    let second = values[DateField::Second];
    let millisecond = values[DateField::Millisecond];
    let offset = if utc {
        0.0
    } else {
        f64::from(activation.context.locale.get_timezone().local_minus_utc()) * 1000.0
    };
    let base = if current.is_valid() {
        Date::from_millis_unclipped(current.time() + offset)
    } else if year.is_some() {
        Date::EPOCH
    } else {
        return Ok(f64::NAN.into());
    };

    let (day, time) = if matches!(adjustment, DateAdjustment::Calendar) {
        // The raw time within the day preserves the timestamp at hour rounding boundaries.
        (
            Date::make_day(
                year.unwrap_or_else(|| f64::from(base.year())),
                month.unwrap_or_else(|| f64::from(base.month())),
                day.unwrap_or_else(|| f64::from(base.date())),
            ),
            base.time_within_day(),
        )
    } else {
        (
            base.day(),
            Date::make_time(
                hour.unwrap_or_else(|| f64::from(base.hours())),
                minute.unwrap_or_else(|| f64::from(base.minutes())),
                second.unwrap_or_else(|| f64::from(base.seconds())),
                millisecond.unwrap_or_else(|| f64::from(base.milliseconds())),
            ),
        )
    };
    let result = Date::from_millis_unclipped(Date::make_date(day, time).time() - offset).clip();
    object.set_date(result);
    Ok(result.time().into())
}

pub fn init_custom_prototype<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_class_object().unwrap();

    let prototype_date_object = DateObject::for_prototype(activation.context, this);

    this.link_prototype(activation.context, prototype_date_object);

    Ok(Value::Undefined)
}

/// Implements `Date`'s instance constructor.
pub fn init<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let timestamp = args.get_optional(0).unwrap_or(Value::Undefined);
    if !matches!(timestamp, Value::Undefined) {
        if args.len() > 1 {
            let mut year = args.get_value(0).coerce_to_number(activation)?;
            let month = args.get_value(1).coerce_to_number(activation)?;
            let day = args
                .get_optional(2)
                .unwrap_or(Value::Integer(1))
                .coerce_to_number(activation)?;
            let hour = args
                .get_optional(3)
                .unwrap_or(Value::Integer(0))
                .coerce_to_number(activation)?;
            let minute = args
                .get_optional(4)
                .unwrap_or(Value::Integer(0))
                .coerce_to_number(activation)?;
            let second = args
                .get_optional(5)
                .unwrap_or(Value::Integer(0))
                .coerce_to_number(activation)?;
            let millisecond = args
                .get_optional(6)
                .unwrap_or(Value::Integer(0))
                .coerce_to_number(activation)?;

            if year < 100.0 {
                year += 1900.0;
            }

            let local_date = Date::make_date(
                Date::make_day(year, month, day),
                Date::make_time(hour, minute, second, millisecond),
            );

            let timezone = activation.context.locale.get_timezone();
            let date = Date::from_millis_unclipped(
                local_date.time() - f64::from(timezone.local_minus_utc()) * 1000.0,
            );

            this.set_date(date);
        } else {
            let timestamp = if let Value::String(date_str) = timestamp {
                parse_full_date(activation, date_str).unwrap_or(f64::NAN)
            } else {
                timestamp.coerce_to_number(activation)?
            };
            this.set_date(Date::from_millis_unclipped(timestamp).clip());
        }
    } else {
        let now = activation.context.locale.get_current_date_time();
        this.set_date(Date::from_millis_unclipped(now.timestamp_millis() as f64));
    }

    Ok(Value::Undefined)
}

pub fn call_handler<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    activation.avm2().classes().date.construct(activation, &[])
}

/// Implements `getTime` method.
pub fn get_time<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    Ok(this.date().time().into())
}

/// Implements `setTime` method.
pub fn _set_time<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let new_date = Date::from_millis_unclipped(args.get_f64(0)).clip();
    this.set_date(new_date);
    Ok(new_date.time().into())
}

/// Implements the `getMilliseconds` method.
pub fn get_milliseconds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.milliseconds() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setMilliseconds` method.
pub fn _set_milliseconds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Millisecond => args.get_optional(0),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, false)
}

/// Implements the `getSeconds` method.
pub fn get_seconds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.seconds() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements `setSeconds` method.
pub fn _set_seconds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Second => args.get_optional(0),
        DateField::Millisecond => args.get_optional(1),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, false)
}

/// Implements `getMinutes` method.
pub fn get_minutes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.minutes() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setMinutes` method.
pub fn _set_minutes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Minute => args.get_optional(0),
        DateField::Second => args.get_optional(1),
        DateField::Millisecond => args.get_optional(2),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, false)
}

/// Implements the `getHours` method.
pub fn get_hours<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.hours() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements `setHours` method.
pub fn _set_hours<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Hour => args.get_optional(0),
        DateField::Minute => args.get_optional(1),
        DateField::Second => args.get_optional(2),
        DateField::Millisecond => args.get_optional(3),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, false)
}

/// Implements `getDate` method.
pub fn get_date<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.date() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements `setDate` method.
pub fn _set_date<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Values used to change the date.
        DateField::Day => args.get_optional(0),

        // Extra arguments coerced to match Flash's behavior,
        // but not used to change the date.
        DateField::Hour => args.get_optional(1),
        DateField::Minute => args.get_optional(2),
        DateField::Second => args.get_optional(3),
        DateField::Millisecond => args.get_optional(4),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Calendar, false)
}

/// Implements the `getMonth` method.
pub fn get_month<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.month() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setMonth` method.
pub fn _set_month<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Values used to change the date.
        DateField::Month => args.get_optional(0),
        DateField::Day => args.get_optional(1),

        // Extra arguments coerced to match Flash's behavior,
        // but not used to change the date.
        DateField::Hour => args.get_optional(2),
        DateField::Minute => args.get_optional(3),
        DateField::Second => args.get_optional(4),
        DateField::Millisecond => args.get_optional(5),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Calendar, false)
}

/// Implements the `getFullYear` method.
pub fn get_full_year<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.year() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setFullYear` method.
pub fn _set_full_year<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Values used to change the date.
        DateField::Year => args.get_optional(0),
        DateField::Month => args.get_optional(1),
        DateField::Day => args.get_optional(2),

        // Extra arguments coerced to match Flash's behavior,
        // but not used to change the date.
        DateField::Hour => args.get_optional(3),
        DateField::Minute => args.get_optional(4),
        DateField::Second => args.get_optional(5),
        DateField::Millisecond => args.get_optional(6),
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Calendar, false)
}

/// Implements the `getDay` method.
pub fn get_day<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = local_date(this.date(), activation.context.locale.get_timezone());

    if date.is_valid() {
        Ok((date.week_day() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `getUTCMilliseconds` method.
pub fn get_utc_milliseconds<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.milliseconds() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCMilliseconds` method.
pub fn _set_utc_milliseconds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Millisecond => args.get_optional(0),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, true)
}

/// Implements the `getUTCSeconds` method.
pub fn get_utc_seconds<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.seconds() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCSeconds` method.
pub fn _set_utc_seconds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Second => args.get_optional(0),
        DateField::Millisecond => args.get_optional(1),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, true)
}

/// Implements the `getUTCMinutes` method.
pub fn get_utc_minutes<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.minutes() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCMinutes` method.
pub fn _set_utc_minutes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Minute => args.get_optional(0),
        DateField::Second => args.get_optional(1),
        DateField::Millisecond => args.get_optional(2),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, true)
}

/// Implements the `getUTCHours` method.
pub fn get_utc_hours<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.hours() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCHours` method.
pub fn _set_utc_hours<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Only these arguments are used; extra arguments are ignored.
        DateField::Hour => args.get_optional(0),
        DateField::Minute => args.get_optional(1),
        DateField::Second => args.get_optional(2),
        DateField::Millisecond => args.get_optional(3),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Time, true)
}

/// Implements the `getUTCDate` method.
pub fn get_utc_date<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.date() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCDate` method.
pub fn _set_utc_date<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Values used to change the date.
        DateField::Day => args.get_optional(0),

        // Extra arguments coerced to match Flash's behavior,
        // but not used to change the date.
        DateField::Hour => args.get_optional(1),
        DateField::Minute => args.get_optional(2),
        DateField::Second => args.get_optional(3),
        DateField::Millisecond => args.get_optional(4),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Calendar, true)
}

/// Implements the `getUTCMonth` method.
pub fn get_utc_month<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.month() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCMonth` method.
pub fn _set_utc_month<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Values used to change the date.
        DateField::Month => args.get_optional(0),
        DateField::Day => args.get_optional(1),

        // Extra arguments coerced to match Flash's behavior,
        // but not used to change the date.
        DateField::Hour => args.get_optional(2),
        DateField::Minute => args.get_optional(3),
        DateField::Second => args.get_optional(4),
        DateField::Millisecond => args.get_optional(5),
        _ => None,
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Calendar, true)
}

/// Implements the `getUTCFullYear` method.
pub fn get_utc_full_year<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.year() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `setUTCFullYear` method.
pub fn _set_utc_full_year<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap().as_date_object().unwrap();
    let fields = enum_map! {
        // Values used to change the date.
        DateField::Year => args.get_optional(0),
        DateField::Month => args.get_optional(1),
        DateField::Day => args.get_optional(2),

        // Extra arguments coerced to match Flash's behavior,
        // but not used to change the date.
        DateField::Hour => args.get_optional(3),
        DateField::Minute => args.get_optional(4),
        DateField::Second => args.get_optional(5),
        DateField::Millisecond => args.get_optional(6),
    };
    apply_adjustment(activation, this, fields, DateAdjustment::Calendar, true)
}

/// Implements the `getUTCDay` method.
pub fn get_utc_day<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    let date = this.date();

    if date.is_valid() {
        Ok((date.week_day() as f64).into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `getTimezoneOffset` method.
pub fn get_timezone_offset<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_date_object().unwrap();

    if this.date().is_valid() {
        let timezone = activation.context.locale.get_timezone();
        let offset = f64::from(timezone.utc_minus_local()) / 60.0;
        Ok(offset.into())
    } else {
        Ok(f64::NAN.into())
    }
}

/// Implements the `UTC` class method.
pub fn utc<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let mut year = args.get_value(0).coerce_to_number(activation)?;
    let month = args.get_value(1).coerce_to_number(activation)?;
    let day = args.get_value(2).coerce_to_number(activation)?;
    let hour = args.get_value(3).coerce_to_number(activation)?;
    let minute = args.get_value(4).coerce_to_number(activation)?;
    let second = args.get_value(5).coerce_to_number(activation)?;
    let millisecond = args.get_value(6).coerce_to_number(activation)?;

    if year < 100.0 {
        year += 1900.0;
    }

    let date = Date::make_date(
        Date::make_day(year, month, day),
        Date::make_time(hour, minute, second, millisecond),
    );

    Ok(date.time().into())
}

/// Implements the `toString` method.
pub fn to_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_date_object().unwrap();
    let date = this.date();

    if !date.is_valid() {
        return Ok(istr!("Invalid Date").into());
    }

    let timezone = activation.context.locale.get_timezone();
    let local = local_date(date, timezone);
    let value = format!(
        "{} {} {} {:02}:{:02}:{:02} GMT{} {}",
        WEEKDAY_NAMES[local.week_day() as usize],
        MONTH_NAMES[local.month() as usize],
        local.date(),
        local.hours(),
        local.minutes(),
        local.seconds(),
        format_timezone(timezone),
        local.year(),
    );

    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

/// Implements the `toUTCString` method.
pub fn to_utc_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_date_object().unwrap();
    let date = this.date();

    if !date.is_valid() {
        return Ok(istr!("Invalid Date").into());
    }

    let value = format!(
        "{} {} {} {:02}:{:02}:{:02} {} UTC",
        WEEKDAY_NAMES[date.week_day() as usize],
        MONTH_NAMES[date.month() as usize],
        date.date(),
        date.hours(),
        date.minutes(),
        date.seconds(),
        date.year(),
    );

    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

/// Implements the `toLocaleString` method.
pub fn to_locale_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_date_object().unwrap();
    let date = this.date();

    if !date.is_valid() {
        return Ok(istr!("Invalid Date").into());
    }

    let local = local_date(date, activation.context.locale.get_timezone());
    let value = format!(
        "{} {} {} {} {:02}:{:02}:{:02} {}",
        WEEKDAY_NAMES[local.week_day() as usize],
        MONTH_NAMES[local.month() as usize],
        local.date(),
        local.year(),
        local.hours(),
        local.minutes(),
        local.seconds(),
        format_ampm(local.hours()),
    );

    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

/// Implements the `toTimeString` method.
pub fn to_time_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_date_object().unwrap();
    let date = this.date();

    if !date.is_valid() {
        return Ok(istr!("Invalid Date").into());
    }

    let timezone = activation.context.locale.get_timezone();
    let local = local_date(date, timezone);
    let value = format!(
        "{:02}:{:02}:{:02} GMT{}",
        local.hours(),
        local.minutes(),
        local.seconds(),
        format_timezone(timezone),
    );

    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

/// Implements the `toLocaleTimeString` method.
pub fn to_locale_time_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_date_object().unwrap();
    let date = this.date();

    if !date.is_valid() {
        return Ok(istr!("Invalid Date").into());
    }

    let local = local_date(date, activation.context.locale.get_timezone());
    let value = format!(
        "{:02}:{:02}:{:02} {}",
        local.hours(),
        local.minutes(),
        local.seconds(),
        format_ampm(local.hours()),
    );

    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

/// Implements the `toDateString` & `toLocaleDateString` method.
pub fn to_date_string<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let this = this.as_date_object().unwrap();
    let date = this.date();

    if !date.is_valid() {
        return Ok(istr!("Invalid Date").into());
    }

    let local = local_date(date, activation.context.locale.get_timezone());
    let value = format!(
        "{} {} {} {}",
        WEEKDAY_NAMES[local.week_day() as usize],
        MONTH_NAMES[local.month() as usize],
        local.date(),
        local.year(),
    );

    Ok(AvmString::new_utf8(activation.gc(), value).into())
}

/// Implements the `parse` class method.
pub fn parse<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let date_str = args.get_value(0).coerce_to_string(activation)?;

    Ok(parse_full_date(activation, date_str)
        .unwrap_or(f64::NAN)
        .into())
}
