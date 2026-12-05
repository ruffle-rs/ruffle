use crate::avm1::clamp::Clamp;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{Activation, Error, NativeObject, Object, Value};
use crate::backend::locale::LocaleBackend;
use crate::string::AvmString;
use gc_arena::Gc;
use ruffle_macros::istr;
use std::cell::Cell;

#[inline]
fn rem_euclid_i32(lhs: f64, rhs: i32) -> i32 {
    let result = (lhs % f64::from(rhs)).clamp_to_i32();
    if result < 0 { result + rhs } else { result }
}

/// Date and time, represented by milliseconds since epoch.
#[derive(Copy, Clone, PartialEq, PartialOrd, Debug)]
#[repr(transparent)]
pub struct Date(f64);

impl Date {
    const MS_PER_SECOND: i32 = 1000;
    const SECONDS_PER_MINUTE: i32 = 60;
    const MS_PER_MINUTE: i32 = Self::MS_PER_SECOND * Self::SECONDS_PER_MINUTE;
    const MINUTES_PER_HOUR: i32 = 60;
    const MS_PER_HOUR: i32 = Self::MS_PER_MINUTE * Self::MINUTES_PER_HOUR;
    const HOURS_PER_DAY: i32 = 24;
    const MS_PER_DAY: i32 = Self::MS_PER_HOUR * Self::HOURS_PER_DAY;

    const MONTH_OFFSETS: [[u16; 13]; 2] = [
        [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365],
        [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335, 366], // Leap year
    ];

    const EPOCH: Self = Self(0.0);
    const INVALID: Self = Self(f64::NAN);

    /// Create from specified date and time.
    fn new(
        mut year: f64,
        month: f64,
        date: f64,
        hour: f64,
        minute: f64,
        second: f64,
        millisecond: f64,
    ) -> Self {
        if year < 100.0 {
            year += 1900.0;
        }
        Self::make_date(
            Self::make_day(year, month, date),
            Self::make_time(hour, minute, second, millisecond),
        )
    }

    pub fn from_utc(date_time: chrono::DateTime<chrono::Utc>) -> Self {
        Self(date_time.timestamp_millis() as f64)
    }

    /// Create from current date and time.
    fn now(locale: &dyn LocaleBackend) -> Self {
        Self(locale.get_current_date_time().timestamp_millis() as f64)
    }

    /// Get milliseconds since epoch.
    pub const fn time(self) -> f64 {
        self.0
    }

    fn is_valid(self) -> bool {
        self.0.is_finite()
    }

    /// ECMA-262 Day - Get days since epoch.
    fn day(self) -> f64 {
        (self.0 / f64::from(Self::MS_PER_DAY)).floor()
    }

    /// ECMA-262 TimeWithinDay - Get milliseconds within day.
    fn time_within_day(self, swf_version: u8) -> f64 {
        if swf_version > 7 {
            self.0.rem_euclid(Self::MS_PER_DAY.into())
        } else {
            self.0 % f64::from(Self::MS_PER_DAY)
        }
    }

    /// ECMA-262 DayFromYear - Return days passed since epoch to January 1st of `year`.
    fn day_from_year(year: f64) -> f64 {
        (365.0 * (year - 1970.0)) + ((year - 1969.0) / 4.0).floor()
            - ((year - 1901.0) / 100.0).floor()
            + ((year - 1601.0) / 400.0).floor()
    }

    /// ECMA-262 TimeFromYear - Return January 1st of `year`.
    fn from_year(year: i32) -> Self {
        Self(f64::from(Self::MS_PER_DAY) * Self::day_from_year(year.into()))
    }

    /// ECMA-262 YearFromTime - Get year.
    fn year(self) -> i32 {
        let day = self.day();
        // Perform binary search to find the largest `year: i32` such that `Self::from_year(year) <= *self`.
        let mut low =
            ((day / if self < Self::EPOCH { 365.0 } else { 366.0 }).floor()).clamp_to_i32() + 1970;
        let mut high =
            ((day / if self < Self::EPOCH { 366.0 } else { 365.0 }).ceil()).clamp_to_i32() + 1970;
        while low < high {
            let pivot = ((f64::from(low) + f64::from(high)) / 2.0).clamp_to_i32();
            if Self::from_year(pivot) <= self {
                if Self::from_year(pivot + 1) > self {
                    return pivot;
                }
                low = pivot + 1;
            } else {
                debug_assert!(Self::from_year(pivot) > self);
                high = pivot - 1;
            }
        }
        low
    }

    /// Determine whether or not `year` is a leap year (i.e. has 366 days instead of 365).
    const fn is_leap_year(year: i32) -> bool {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }

    /// ECMA-262 InLeapYear
    fn in_leap_year(self) -> bool {
        Self::is_leap_year(self.year())
    }

    /// ECMA-262 MonthFromTime - Get month (0-11).
    fn month(self) -> i32 {
        let day = self.day_within_year();
        let in_leap_year = self.in_leap_year();
        for i in 0..11 {
            if day < Self::MONTH_OFFSETS[usize::from(in_leap_year)][i as usize + 1] as i32 {
                return i;
            }
        }
        11
    }

    /// ECMA-262 DayWithinYear - Get days within year (0-365).
    fn day_within_year(self) -> i32 {
        (self.day() - Self::day_from_year(self.year().into())).clamp_to_i32()
    }

    /// ECMA-262 DateFromTime - Get days within month (1-31).
    fn date(self) -> i32 {
        let month = self.month();
        let month_offset = Self::MONTH_OFFSETS[usize::from(self.in_leap_year())][month as usize];
        self.day_within_year() - i32::from(month_offset) + 1
    }

    /// ECMA-262 WeekDay - Get days within week (0-6).
    fn week_day(self) -> i32 {
        rem_euclid_i32(self.day() + 4.0, 7)
    }

    /// ECMA-262 LocalTZA - Get local timezone adjustment in milliseconds.
    fn local_tza(self, _is_utc: bool, locale: &dyn LocaleBackend) -> i32 {
        // TODO: Honor `is_utc` flag.
        locale.get_timezone().local_minus_utc() * Self::MS_PER_SECOND
    }

    /// ECMA-262 LocalTime - Convert from UTC to local timezone.
    fn local(self, locale: &dyn LocaleBackend) -> Self {
        Self(self.0 + f64::from(self.local_tza(true, locale)))
    }

    /// ECMA-262 UTC - Convert from local timezone to UTC.
    fn utc(self, locale: &dyn LocaleBackend) -> Self {
        Self(self.0 - f64::from(self.local_tza(false, locale)))
    }

    /// Get timezone offset in minutes.
    fn timezone_offset(self, locale: &dyn LocaleBackend) -> f64 {
        (self.0 - self.local(locale).0) / f64::from(Self::MS_PER_MINUTE)
    }

    /// ECMA-262 HourFromTime - Get hours (0-23).
    fn hours(self) -> i32 {
        rem_euclid_i32(
            ((self.0 + 0.5) / f64::from(Self::MS_PER_HOUR)).floor(),
            Self::HOURS_PER_DAY,
        )
    }

    /// ECMA-262 MinFromTime - Get minutes (0-59).
    fn minutes(self) -> i32 {
        rem_euclid_i32(
            (self.0 / f64::from(Self::MS_PER_MINUTE)).floor(),
            Self::MINUTES_PER_HOUR,
        )
    }

    /// ECMA-262 SecFromTime - Get seconds (0-59).
    fn seconds(self) -> i32 {
        rem_euclid_i32(
            (self.0 / f64::from(Self::MS_PER_SECOND)).floor(),
            Self::SECONDS_PER_MINUTE,
        )
    }

    /// ECMA-262 msFromTime - Get milliseconds (0-999).
    fn milliseconds(self) -> i32 {
        rem_euclid_i32(self.0, Self::MS_PER_SECOND)
    }

    /// ECMA-262 MakeTime
    fn make_time(hours: f64, minutes: f64, seconds: f64, milliseconds: f64) -> f64 {
        let hours = hours.floor(); // TODO: Round towards zero.
        let minutes = minutes.floor(); // TODO: Round towards zero.
        let seconds = seconds.floor(); // TODO: Round towards zero.
        let milliseconds = milliseconds.floor(); // TODO: Round towards zero.

        hours * f64::from(Self::MS_PER_HOUR)
            + minutes * f64::from(Self::MS_PER_MINUTE)
            + seconds * f64::from(Self::MS_PER_SECOND)
            + milliseconds
    }

    fn day_from_month(year: f64, month: f64) -> f64 {
        let year = year.clamp_to_i32();
        let month = month.floor().clamp_to_i32();
        if !(0..12).contains(&month) {
            return f64::NAN;
        }
        let is_leap_year = Self::is_leap_year(year);
        let month_offset = Self::MONTH_OFFSETS[usize::from(is_leap_year)][month as usize];
        Self::day_from_year(year.into()) + f64::from(month_offset)
    }

    /// ECMA-262 MakeDay
    fn make_day(year: f64, month: f64, date: f64) -> f64 {
        let mut year = year.floor(); // TODO: Round towards zero.
        let month = month.floor(); // TODO: Round towards zero.
        let date = date.floor(); // TODO: Round towards zero.

        year += (month / 12.0).floor();
        let month = month.rem_euclid(12.0);

        Self::day_from_month(year, month) + date - 1.0
    }

    /// ECMA-262 MakeDate - Create from days since epoch and milliseconds within day.
    fn make_date(day: f64, time: f64) -> Self {
        Self(day * f64::from(Self::MS_PER_DAY) + time)
    }

    /// ECMA-262 TimeClip
    fn clip(self) -> Self {
        const LIMIT: f64 = 100_000_000.0 * Date::MS_PER_DAY as f64;
        if !self.is_valid() || self.0.abs() > LIMIT {
            return Self::INVALID;
        }

        Self(self.0.floor())
    }

    /// Format this date as its ECMA-262 string representation, e.g.
    /// `"Sat Feb 3 04:05:06 GMT+0545 2001"`.
    fn to_string(self, locale: &dyn LocaleBackend) -> String {
        if !self.is_valid() {
            return "Invalid Date".to_string();
        }

        const DAYS_OF_WEEK: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];

        let timezone_offset = (-self.timezone_offset(locale)).clamp_to_i32();
        format!(
            "{} {} {} {:02}:{:02}:{:02} GMT{}{:02}{:02} {}",
            DAYS_OF_WEEK[self.week_day() as usize],
            MONTHS[self.month() as usize],
            self.date(),
            self.hours(),
            self.minutes(),
            self.seconds(),
            if timezone_offset < 0 { '-' } else { '+' },
            timezone_offset.abs() / Self::MINUTES_PER_HOUR,
            timezone_offset.abs() % Self::MINUTES_PER_HOUR,
            self.year(),
        )
    }
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    use fn method;
    "getFullYear" => method(GET_FULL_YEAR; DONT_ENUM | DONT_DELETE);
    "getYear" => method(GET_YEAR; DONT_ENUM | DONT_DELETE);
    "getMonth" => method(GET_MONTH; DONT_ENUM | DONT_DELETE);
    "getDate" => method(GET_DATE; DONT_ENUM | DONT_DELETE);
    "getDay" => method(GET_DAY; DONT_ENUM | DONT_DELETE);
    "getHours" => method(GET_HOURS; DONT_ENUM | DONT_DELETE);
    "getMinutes" => method(GET_MINUTES; DONT_ENUM | DONT_DELETE);
    "getSeconds" => method(GET_SECONDS; DONT_ENUM | DONT_DELETE);
    "getMilliseconds" => method(GET_MILLISECONDS; DONT_ENUM | DONT_DELETE);
    "setFullYear" => method(SET_FULL_YEAR; DONT_ENUM | DONT_DELETE);
    "setMonth" => method(SET_MONTH; DONT_ENUM | DONT_DELETE);
    "setDate" => method(SET_DATE; DONT_ENUM | DONT_DELETE);
    "setHours" => method(SET_HOURS; DONT_ENUM | DONT_DELETE);
    "setMinutes" => method(SET_MINUTES; DONT_ENUM | DONT_DELETE);
    "setSeconds" => method(SET_SECONDS; DONT_ENUM | DONT_DELETE);
    "setMilliseconds" => method(SET_MILLISECONDS; DONT_ENUM | DONT_DELETE);
    "getTime" => method(GET_TIME; DONT_ENUM | DONT_DELETE);
    "setTime" => method(SET_TIME; DONT_ENUM | DONT_DELETE);
    "getTimezoneOffset" => method(GET_TIMEZONE_OFFSET; DONT_ENUM | DONT_DELETE);
    "toString" => method(TO_STRING; DONT_ENUM | DONT_DELETE);
    "setYear" => method(SET_YEAR; DONT_ENUM | DONT_DELETE);
    "getUTCFullYear" => method(GET_UTC_FULL_YEAR; DONT_ENUM | DONT_DELETE);
    "getUTCYear" => method(GET_UTC_YEAR; DONT_ENUM | DONT_DELETE);
    "getUTCMonth" => method(GET_UTC_MONTH; DONT_ENUM | DONT_DELETE);
    "getUTCDate" => method(GET_UTC_DATE; DONT_ENUM | DONT_DELETE);
    "getUTCDay" => method(GET_UTC_DAY; DONT_ENUM | DONT_DELETE);
    "getUTCHours" => method(GET_UTC_HOURS; DONT_ENUM | DONT_DELETE);
    "getUTCMinutes" => method(GET_UTC_MINUTES; DONT_ENUM | DONT_DELETE);
    "getUTCSeconds" => method(GET_UTC_SECONDS; DONT_ENUM | DONT_DELETE);
    "getUTCMilliseconds" => method(GET_UTC_MILLISECONDS; DONT_ENUM | DONT_DELETE);
    "setUTCFullYear" => method(SET_UTC_FULL_YEAR; DONT_ENUM | DONT_DELETE);
    "setUTCMonth" => method(SET_UTC_MONTH; DONT_ENUM | DONT_DELETE);
    "setUTCDate" => method(SET_UTC_DATE; DONT_ENUM | DONT_DELETE);
    "setUTCHours" => method(SET_UTC_HOURS; DONT_ENUM | DONT_DELETE);
    "setUTCMinutes" => method(SET_UTC_MINUTES; DONT_ENUM | DONT_DELETE);
    "setUTCSeconds" => method(SET_UTC_SECONDS; DONT_ENUM | DONT_DELETE);
    "setUTCMilliseconds" => method(SET_UTC_MILLISECONDS; DONT_ENUM | DONT_DELETE);
    // FIXME: this should the **same** function object as `getTime`, not a copy.
    "valueOf" => method(GET_TIME; DONT_ENUM | DONT_DELETE);
};

const OBJECT_DECLS: StaticDeclarations = declare_static_properties! {
    use fn method;
    "UTC" => method(UTC; DONT_ENUM | DONT_DELETE | READ_ONLY);
};

/// Construct a native AMF0 Date using the resolved script-visible constructor.
fn construct_amf0_date<'gc>(
    activation: &mut Activation<'_, 'gc>,
    constructor: Object<'gc>,
    time: f64,
) -> Value<'gc> {
    let Ok(Value::Object(object)) = constructor.construct(activation, &[]) else {
        return Value::Undefined;
    };

    // AMF0 supplies the timestamp separately from the zero-argument
    // construction that Flash performs.
    if let NativeObject::Date(date) = object.native() {
        date.set(Date(time));
    }

    object.into()
}

/// Instantiate an AMF0 Date using a previously resolved native Date constructor.
///
/// SharedObject resolves the global Date binding once before deserializing its
/// contents. Script-defined constructors cause the SharedObject load to fail
/// before deserialization; missing and non-callable bindings produce undefined.
pub(crate) fn from_amf0_with_native_constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    constructor: Option<Object<'gc>>,
    time: f64,
) -> Value<'gc> {
    let Some(constructor) = constructor else {
        return Value::Undefined;
    };

    construct_amf0_date(activation, constructor, time)
}

/// A script-defined Date construction deferred until after the receiving callback.
pub(crate) struct DeferredDateConstruction<'gc> {
    constructor: Object<'gc>,
    object: Object<'gc>,
}

impl<'gc> DeferredDateConstruction<'gc> {
    pub(crate) fn initialize(self, activation: &mut Activation<'_, 'gc>) {
        // Flash exposes the newly allocated object to the receiving callback,
        // then invokes the script-defined Date constructor.
        let _ = self
            .constructor
            .construct_on_existing(activation, self.object, &[]);
    }
}

/// Create a Date value from AMF0, deferring a script-defined constructor until after the callback.
pub(crate) fn from_deferred_amf0<'gc>(
    activation: &mut Activation<'_, 'gc>,
    time: f64,
    deferred_dates: &mut Vec<DeferredDateConstruction<'gc>>,
) -> Value<'gc> {
    // Resolve the script-visible Date binding while deserializing the response,
    // so getters run before the receiving callback.
    let global = activation.global_object();
    let date_name = istr!("Date");
    let Ok(date_binding) = global.get(date_name, activation) else {
        return Value::Undefined;
    };
    let date_binding = if global.has_own_property(activation, date_name)
        && !global.has_own_virtual(activation, date_name)
    {
        // A SWF can hide the global Date property from ordinary property
        // access without removing its stored binding. AMF0 deserialization
        // uses that binding, ignoring its SWF-version visibility flags.
        global
            .get_data(date_name, activation)
            .unwrap_or(date_binding)
    } else {
        // Preserve ordinary lookup behavior for virtual getters and inherited
        // Date bindings.
        date_binding
    };
    let Value::Object(constructor) = date_binding else {
        return Value::Undefined;
    };
    let Some(function) = constructor.as_function() else {
        return Value::Undefined;
    };

    // Native Date construction initializes the timestamp immediately. Only
    // script-defined replacements need to be deferred until after the callback.
    if function.has_native_constructor() {
        return construct_amf0_date(activation, constructor, time);
    }

    // Resolve the stored prototype without invoking a virtual prototype
    // getter, and defer the script constructor until after the receiving callback returns.
    let object = Object::new(
        &activation.context.strings,
        constructor.prototype(activation),
    );
    deferred_dates.push(DeferredDateConstruction {
        constructor,
        object,
    });

    object.into()
}

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.native_class(
        table_constructor!(method),
        Some(function),
        super_proto,
        PropertyOrder::PrototypeFirst,
    );
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    context.define_properties_on(class.constr, OBJECT_DECLS(context));
    class
}

/// ECMA-262 Date
fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[f64],
) -> Result<Value<'gc>, Error<'gc>> {
    let date = match args[..] {
        [] => {
            let date = Date::now(activation.context.locale);
            if activation.swf_version() > 7 {
                Date(date.time().round())
            } else {
                date
            }
        }
        [timestamp] => Date(timestamp),
        [year, month, ..] => {
            let date = args.get(2).copied().unwrap_or(1.0);
            let hour = args.get(3).copied().unwrap_or(0.0);
            let minute = args.get(4).copied().unwrap_or(0.0);
            let second = args.get(5).copied().unwrap_or(0.0);
            let millisecond = args.get(6).copied().unwrap_or(0.0);
            Date::new(year, month, date, hour, minute, second, millisecond)
                .utc(activation.context.locale)
        }
    };
    this.set_native(
        activation.gc(),
        NativeObject::Date(Gc::new(activation.gc(), Cell::new(date))),
    );
    Ok(this.into())
}

/// `Date()` invoked without `new` returns current date and time as a string, as defined in ECMA-262.
fn function<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(AvmString::new_utf8(
        activation.gc(),
        Date::now(activation.context.locale)
            .local(activation.context.locale)
            .to_string(activation.context.locale),
    )
    .into())
}

/// ECMA-262 Date.UTC
fn utc<'gc>(args: &[f64]) -> Result<Value<'gc>, Error<'gc>> {
    match args[..] {
        [] | [_] => Ok(Value::Undefined),
        [year, month, ..] => {
            let date = args.get(2).copied().unwrap_or(1.0);
            let hour = args.get(3).copied().unwrap_or(0.0);
            let minute = args.get(4).copied().unwrap_or(0.0);
            let second = args.get(5).copied().unwrap_or(0.0);
            let millisecond = args.get(6).copied().unwrap_or(0.0);
            let date = Date::new(year, month, date, hour, minute, second, millisecond);
            Ok(date.time().into())
        }
    }
}

pub mod method {
    pub const GET_FULL_YEAR: u16 = 0;
    pub const GET_YEAR: u16 = 1;
    pub const GET_MONTH: u16 = 2;
    pub const GET_DATE: u16 = 3;
    pub const GET_DAY: u16 = 4;
    pub const GET_HOURS: u16 = 5;
    pub const GET_MINUTES: u16 = 6;
    pub const GET_SECONDS: u16 = 7;
    pub const GET_MILLISECONDS: u16 = 8;
    pub const SET_FULL_YEAR: u16 = 9;
    pub const SET_MONTH: u16 = 10;
    pub const SET_DATE: u16 = 11;
    pub const SET_HOURS: u16 = 12;
    pub const SET_MINUTES: u16 = 13;
    pub const SET_SECONDS: u16 = 14;
    pub const SET_MILLISECONDS: u16 = 15;
    pub const GET_TIME: u16 = 16;
    pub const SET_TIME: u16 = 17;
    pub const GET_TIMEZONE_OFFSET: u16 = 18;
    pub const TO_STRING: u16 = 19;
    pub const SET_YEAR: u16 = 20;
    pub const CONSTRUCTOR: u16 = 256;

    pub const UTC: u16 = 257;
    pub const GET_UTC_FULL_YEAR: u16 = 128 + GET_FULL_YEAR;
    pub const GET_UTC_YEAR: u16 = 128 + GET_YEAR;
    pub const GET_UTC_MONTH: u16 = 128 + GET_MONTH;
    pub const GET_UTC_DATE: u16 = 128 + GET_DATE;
    pub const GET_UTC_DAY: u16 = 128 + GET_DAY;
    pub const GET_UTC_HOURS: u16 = 128 + GET_HOURS;
    pub const GET_UTC_MINUTES: u16 = 128 + GET_MINUTES;
    pub const GET_UTC_SECONDS: u16 = 128 + GET_SECONDS;
    pub const GET_UTC_MILLISECONDS: u16 = 128 + GET_MILLISECONDS;
    pub const SET_UTC_FULL_YEAR: u16 = 128 + SET_FULL_YEAR;
    pub const SET_UTC_MONTH: u16 = 128 + SET_MONTH;
    pub const SET_UTC_DATE: u16 = 128 + SET_DATE;
    pub const SET_UTC_HOURS: u16 = 128 + SET_HOURS;
    pub const SET_UTC_MINUTES: u16 = 128 + SET_MINUTES;
    pub const SET_UTC_SECONDS: u16 = 128 + SET_SECONDS;
    pub const SET_UTC_MILLISECONDS: u16 = 128 + SET_MILLISECONDS;
}

pub fn method<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
    mut index: u16,
) -> Result<Value<'gc>, Error<'gc>> {
    use method::*;

    let mut values = Vec::with_capacity(7);
    for arg in args.iter().take(7) {
        if arg == &Value::Undefined {
            break;
        }
        values.push(arg.coerce_to_f64(activation)?);
    }
    let args = values;

    match index {
        CONSTRUCTOR => return constructor(activation, this, &args),
        UTC => return utc(&args),
        _ => {}
    }

    let NativeObject::Date(date_ref) = this.native() else {
        return Ok(Value::Undefined);
    };
    let date = date_ref.get();

    match index {
        GET_TIME => return Ok(date.time().into()),
        SET_TIME => {
            let timestamp = args.first().copied().unwrap_or(f64::NAN);
            let new_date = Date(timestamp).clip();
            date_ref.set(new_date);
            return Ok(new_date.time().into());
        }
        GET_TIMEZONE_OFFSET => {
            return Ok(date.timezone_offset(activation.context.locale).into());
        }
        _ => {}
    }

    // Map method `index` to local counterpart.
    let is_utc = index >= 128;
    if is_utc {
        index -= 128;
    }

    // Return `NaN` for invalid dates.
    let is_get = matches!(
        index,
        GET_FULL_YEAR..=GET_MILLISECONDS | GET_TIME | GET_TIMEZONE_OFFSET
    );
    if is_get && date.time().is_nan() {
        return Ok(f64::NAN.into());
    }

    // Handle `setYear()` using `setFullYear()`.
    let is_set_year = index == SET_YEAR;
    if is_set_year {
        index = SET_FULL_YEAR;
    }

    let arg = |i: u16| {
        i.checked_sub(index)
            .and_then(|i| args.get(usize::from(i)))
            .copied()
            .or_else(|| (i == index).then_some(f64::NAN))
    };

    let date = if is_utc {
        date
    } else {
        date.local(activation.context.locale)
    };

    let set_date = |day: f64, time: f64, locale: &dyn LocaleBackend| {
        let mut date = Date::make_date(day, time);
        if !is_utc {
            date = date.utc(locale);
        }
        date = date.clip();
        date_ref.set(date);
        date.time()
    };

    Ok(match index {
        GET_FULL_YEAR => date.year().into(),
        GET_YEAR => (date.year() - 1900).into(),
        GET_MONTH => date.month().into(),
        GET_DATE => date.date().into(),
        GET_DAY => date.week_day().into(),
        GET_HOURS => date.hours().into(),
        GET_MINUTES => date.minutes().into(),
        GET_SECONDS => date.seconds().into(),
        GET_MILLISECONDS => date.milliseconds().into(),
        SET_FULL_YEAR..=SET_DATE => {
            let year = arg(SET_FULL_YEAR).map_or_else(
                || date.year().into(),
                |mut year| {
                    if is_set_year && year >= 0.0 && year <= 99.0 {
                        year += 1900.0;
                    }
                    year
                },
            );
            let mut month = arg(SET_MONTH).unwrap_or_else(|| date.month().into());
            if index == SET_MONTH && month.is_nan() {
                // `setMonth()` special case.
                month = 0.0;
            }
            let new_date = arg(SET_DATE).unwrap_or_else(|| {
                let new_date = date.date().into();
                if index == SET_MONTH && activation.swf_version() > 6 {
                    // TODO: `setMonth()` special case.
                }
                new_date
            });
            set_date(
                Date::make_day(year, month, new_date),
                date.time_within_day(activation.swf_version()),
                activation.context.locale,
            )
            .into()
        }
        SET_HOURS..=SET_MILLISECONDS => {
            let hours = arg(SET_HOURS).unwrap_or_else(|| date.hours().into());
            let mut minutes = arg(SET_MINUTES).unwrap_or_else(|| date.minutes().into());
            let mut seconds = arg(SET_SECONDS).unwrap_or_else(|| date.seconds().into());
            let mut milliseconds =
                arg(SET_MILLISECONDS).unwrap_or_else(|| date.milliseconds().into());
            if index == SET_MINUTES {
                // `setMinutes()` special case.
                minutes = minutes.clamp_to_i32().into();
                seconds = seconds.clamp_to_i32().into();
                milliseconds = milliseconds.clamp_to_i32().into();
            }
            set_date(
                date.day(),
                Date::make_time(hours, minutes, seconds, milliseconds),
                activation.context.locale,
            )
            .into()
        }
        TO_STRING => {
            AvmString::new_utf8(activation.gc(), date.to_string(activation.context.locale)).into()
        }
        GET_TIME..=GET_TIMEZONE_OFFSET | SET_YEAR.. => unreachable!(), // Handled above.
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avm1::error::Error;
    use crate::avm1::function::FunctionObject;
    use crate::avm1::test_utils::with_avm;

    #[test]
    fn amf0_date_returns_undefined_when_native_constructor_declines() {
        with_avm(8, |activation, _| -> Result<(), Error> {
            let prototype = Object::new(
                &activation.context.strings,
                Some(activation.prototypes().object),
            );
            let constructor = FunctionObject::constructor(|_, _, _| Ok(Value::Undefined), None)
                .build(&activation.context.strings, None, Some(prototype));

            // A native constructor may decline to initialize an instance.
            assert_eq!(
                from_amf0_with_native_constructor(activation, Some(constructor), 1234.0),
                Value::Undefined
            );
            Ok(())
        });
    }
}
