//! AVM2 date calculations and parsing.

use crate::avm2::activation::Activation;
use crate::string::{AvmString, WStr, utils as string_utils};
use chrono::FixedOffset;
use enum_map::Enum;

#[derive(Default)]
struct ParsedDateFields {
    year: Option<f64>,
    month: Option<f64>,
    day: Option<f64>,
    hour: Option<f64>,
    minute: Option<f64>,
    second: Option<f64>,
}

pub(super) fn local_date(date: Date, timezone: FixedOffset) -> Date {
    if !date.is_valid() {
        return Date::INVALID;
    }

    Date::from_millis_unclipped(date.time() + f64::from(timezone.local_minus_utc()) * 1000.0)
}

#[derive(Clone, Copy, Enum)]
pub(super) enum DateField {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
    Millisecond,
}

pub(super) const WEEKDAY_NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub(super) const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub(super) fn format_ampm(hour: i32) -> &'static str {
    if hour < 12 { "AM" } else { "PM" }
}

pub(super) fn format_timezone(timezone: FixedOffset) -> String {
    let seconds = timezone.local_minus_utc();
    let sign = if seconds >= 0 { '+' } else { '-' };
    let minutes = seconds.unsigned_abs() / 60;

    format!("{}{:02}{:02}", sign, minutes / 60, minutes % 60)
}

/// Parse a date, in any of the three formats: YYYY/MM/DD, MM/DD/YYYY, Mon/DD/YYYY.
/// The output will always be: (year, month, day), or None if format is invalid.
fn parse_date(item: &WStr) -> Option<(u32, u32, u32)> {
    let mut iter = item.split(b'/');
    let first = iter.next()?;
    let parsed = if first.len() == 4 {
        // If the first item in this date is 4 characters long, we parse as YYYY/MM/DD
        let month = iter.next()?;
        if month.len() != 2 {
            return None;
        }
        let day = iter.next()?;
        if day.len() != 2 {
            return None;
        }
        (
            first.parse::<u32>().ok()?,
            month.parse::<u32>().ok()?.checked_sub(1)?,
            day.parse::<u32>().ok()?,
        )
    } else if first.len() == 2 {
        // If the first item in this date is 2 characters long, we parse as MM/DD/YYYY
        let day = iter.next()?;
        if day.len() != 2 {
            return None;
        }
        let year = iter.next()?;
        if year.len() != 4 {
            return None;
        }
        (
            year.parse::<u32>().ok()?,
            first.parse::<u32>().ok()?.checked_sub(1)?,
            day.parse::<u32>().ok()?,
        )
    } else if first.len() == 3 {
        // If the first item in this date is 3 characters long, we parse as Mon/DD/YYYY

        // First lets parse the Month
        let month = parse_mon(first)?;
        let day = iter.next()?;
        if day.len() != 2 {
            return None;
        }
        let year = iter.next()?;
        if year.len() != 4 {
            return None;
        }
        (
            year.parse::<u32>().ok()?,
            month as u32,
            day.parse::<u32>().ok()?,
        )
    } else {
        return None;
    };
    if iter.next().is_some() {
        // the iterator should have been empty
        return None;
    }
    Some(parsed)
}

/// Convert a month abbreviation to a number.
fn parse_mon(item: &WStr) -> Option<usize> {
    const MONTHS: [&[u8]; 12] = [
        b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov",
        b"Dec",
    ];
    MONTHS.iter().position(|&x| x == item)
}

/// Parses HH:MM:SS. The output is always (hours, minutes, seconds), or None if format was invalid.
fn parse_hms(item: &WStr) -> Option<(u32, u32, u32)> {
    let mut iter = item.split(b':');
    let hours = iter.next()?;
    if hours.len() != 2 {
        return None;
    }
    let minutes = iter.next()?;
    if minutes.len() != 2 {
        return None;
    }
    let seconds = iter.next()?;
    if seconds.len() != 2 {
        return None;
    }
    if iter.next().is_some() {
        // the iterator should have been empty
        return None;
    }
    Some((
        hours.parse::<u32>().ok()?,
        minutes.parse::<u32>().ok()?,
        seconds.parse::<u32>().ok()?,
    ))
}

pub(super) fn parse_full_date<'gc>(
    activation: &mut Activation<'_, 'gc>,
    date: AvmString<'gc>,
) -> Option<f64> {
    const DAYS: [&[u8]; 7] = [b"Sun", b"Mon", b"Tue", b"Wed", b"Thu", b"Fri", b"Sat"];

    let timezone = activation.context.locale.get_timezone();
    let mut final_time = ParsedDateFields::default();
    let mut new_timezone = None;
    // The Date parser is flash is super flexible, so we need to go through each item individually and parse it to match Flash.
    // NOTE: DateTime::parse_from_str is not flexible enough for this, so we need to parse manually.
    for item in date
        .split(string_utils::swf_is_whitespace)
        .filter(|s| !s.is_empty())
    {
        if let Some((year, month, day)) = parse_date(item) {
            // Parse YYYY/MM/DD, MM/DD/YYYY, Mon/DD/YYYY

            // First we check if the fields we are going to set have already been set, if they are, we return NaN.
            // The same logic applies for all other if/else branches.
            if final_time.year.is_some() || final_time.month.is_some() || final_time.day.is_some() {
                return None;
            }
            final_time.year = Some(year as f64);
            final_time.month = Some(month as f64);
            final_time.day = Some(day as f64);
        } else if let Some((hours, minutes, seconds)) = parse_hms(item) {
            // Parse HH:MM:SS

            if final_time.hour.is_some()
                || final_time.minute.is_some()
                || final_time.second.is_some()
            {
                return None;
            }
            final_time.hour = Some(hours as f64);
            final_time.minute = Some(minutes as f64);
            final_time.second = Some(seconds as f64);
        } else if DAYS.iter().any(|&d| d == item) {
            // Parse abbreviated weekname (Sun, Mon, etc...)
            // DO NOTHING
        } else if let Some(month) = parse_mon(item) {
            // Parse abbreviated month name (Jan, Feb, etc...)
            final_time.month = Some(month as f64);
        } else if item.starts_with(WStr::from_units(b"GMT"))
            || item.starts_with(WStr::from_units(b"UTC"))
        {
            // Parse GMT-HHMM/GMT+HHMM or UTC-HHMM/UTC+HHMM
            // Also handle standalone GMT/UTC (means UTC+0000)

            if new_timezone.is_some() {
                return None;
            }

            if item == b"GMT" || item == b"UTC" {
                new_timezone = Some(FixedOffset::east_opt(0).expect("UTC offset should be valid"));
            } else if item.len() == 8 {
                let (other, tzn) = item.split_at(4);
                if tzn.len() != 4 {
                    return None;
                }
                let (hours, minutes) = tzn.split_at(2);
                let hours = hours.parse::<u32>().ok()?;
                let minutes = minutes.parse::<u32>().ok()?;
                let sign = other.at(3);
                // NOTE: In real flash, invalid (out of bounds) timezones were allowed, but there isn't a way to construct these using FixedOffset.
                // Since it is insanely rare to ever parse a date with an invalid timezone, for now we just return an error.
                new_timezone = Some(if sign == b'-' as u16 {
                    FixedOffset::west_opt(((hours * 60 * 60) + minutes * 60) as i32)?
                } else if sign == b'+' as u16 {
                    FixedOffset::east_opt(((hours * 60 * 60) + minutes * 60) as i32)?
                } else {
                    return None;
                });
            } else {
                return None;
            }
        } else if let Ok(mut num) = item.parse::<u32>() {
            // For now, only accept numbers within the signed 32-bit range.
            if num > i32::MAX as u32 {
                return None;
            }

            // Parse either a day or a year

            // If the number is greater than 70, lets parse as a year
            if num >= 70 {
                if final_time.year.is_some() {
                    return None;
                }
                // If the number is less than 100, we add 1900 to it.
                if num < 100 {
                    num += 1900;
                }
                final_time.year = Some(num as f64);
            // Otherwise, lets parse as a day
            } else {
                if final_time.day.is_some() {
                    return None;
                }
                final_time.day = Some(num as f64)
            }
        } else {
            return None;
        }
    }
    // It is required that year, month, and day all have data.
    if final_time.year.is_none() || final_time.month.is_none() || final_time.day.is_none() {
        return None;
    }
    let timezone = new_timezone.unwrap_or(timezone);
    let local = Date::make_date(
        Date::make_day(final_time.year?, final_time.month?, final_time.day?),
        Date::make_time(
            final_time.hour.unwrap_or(0.0),
            final_time.minute.unwrap_or(0.0),
            final_time.second.unwrap_or(0.0),
            0.0,
        ),
    );

    Some(local.time() - f64::from(timezone.local_minus_utc()) * 1000.0)
}

// TODO: Investigate sharing these date calculations with AVM1 once
// their behavior has been confirmed to match.

/// Date and time represented by milliseconds since the Unix epoch.
///
/// This intentionally stores the raw Flash date value rather than using
/// `chrono::DateTime`. Flash can represent dates outside of chrono's range,
/// and some construction paths can even produce values outside TimeClip's
/// +/- 100,000,000 day range.
#[derive(Copy, Clone, PartialEq, PartialOrd, Debug)]
#[repr(transparent)]
pub struct Date(f64);

impl Date {
    pub(crate) const MS_PER_SECOND: i32 = 1_000;
    pub(crate) const SECONDS_PER_MINUTE: i32 = 60;
    pub(crate) const MS_PER_MINUTE: i32 = Self::MS_PER_SECOND * Self::SECONDS_PER_MINUTE;
    pub(crate) const MINUTES_PER_HOUR: i32 = 60;
    pub(crate) const MS_PER_HOUR: i32 = Self::MS_PER_MINUTE * Self::MINUTES_PER_HOUR;
    pub(crate) const HOURS_PER_DAY: i32 = 24;
    pub(crate) const MS_PER_DAY: i32 = Self::MS_PER_HOUR * Self::HOURS_PER_DAY;

    const MONTH_OFFSETS: [[u16; 13]; 2] = [
        [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365],
        [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335, 366],
    ];

    pub(crate) const EPOCH: Self = Self(0.0);
    pub(crate) const INVALID: Self = Self(f64::NAN);

    pub(crate) const fn from_millis_unclipped(value: f64) -> Self {
        Self(value)
    }

    pub(crate) const fn time(self) -> f64 {
        self.0
    }

    pub(crate) fn is_valid(self) -> bool {
        self.0.is_finite()
    }

    /// ECMA-262 TimeClip.
    pub(crate) fn clip(self) -> Self {
        const LIMIT: f64 = 100_000_000.0 * Date::MS_PER_DAY as f64;

        if !self.is_valid() || self.0.abs() > LIMIT {
            return Self::INVALID;
        }

        Self(self.0.trunc() + 0.0)
    }

    /// ECMA-262 Day.
    pub(crate) fn day(self) -> f64 {
        (self.0 / f64::from(Self::MS_PER_DAY)).floor()
    }

    /// ECMA-262 TimeWithinDay.
    pub(crate) fn time_within_day(self) -> f64 {
        self.0.rem_euclid(f64::from(Self::MS_PER_DAY))
    }

    /// ECMA-262 DayFromYear.
    pub(crate) fn day_from_year(year: f64) -> f64 {
        (365.0 * (year - 1970.0)) + ((year - 1969.0) / 4.0).floor()
            - ((year - 1901.0) / 100.0).floor()
            + ((year - 1601.0) / 400.0).floor()
    }

    /// ECMA-262 TimeFromYear.
    fn from_year(year: i32) -> Self {
        Self(f64::from(Self::MS_PER_DAY) * Self::day_from_year(f64::from(year)))
    }

    /// ECMA-262 YearFromTime.
    pub(crate) fn year(self) -> i32 {
        let day = self.day();

        let mut low =
            Self::year_search_bound((day / if self < Self::EPOCH { 365.0 } else { 366.0 }).floor());
        let mut high =
            Self::year_search_bound((day / if self < Self::EPOCH { 366.0 } else { 365.0 }).ceil());

        while low < high {
            let pivot = ((f64::from(low) + f64::from(high)) / 2.0) as i32;

            if Self::from_year(pivot) <= self {
                if Self::from_year(pivot + 1) > self {
                    return pivot;
                }

                low = pivot + 1;
            } else {
                high = pivot - 1;
            }
        }

        low
    }

    /// Flash's signed 32-bit conversion uses i32::MIN for out-of-range values.
    fn to_i32(value: f64) -> i32 {
        if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&value) {
            value as i32
        } else {
            i32::MIN
        }
    }

    fn year_search_bound(offset: f64) -> i32 {
        // The addition wraps at the signed 32-bit boundary.
        Self::to_i32(offset).wrapping_add(1970)
    }

    pub(crate) const fn is_leap_year(year: i32) -> bool {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }

    fn in_leap_year(self) -> bool {
        Self::is_leap_year(self.year())
    }

    /// ECMA-262 DayWithinYear.
    pub(crate) fn day_within_year(self) -> i32 {
        Self::to_i32(self.day() - Self::day_from_year(f64::from(self.year())))
    }

    /// ECMA-262 MonthFromTime.
    pub(crate) fn month(self) -> i32 {
        let day = self.day_within_year();
        let leap = usize::from(self.in_leap_year());

        for month in 0..11 {
            if day < i32::from(Self::MONTH_OFFSETS[leap][month + 1]) {
                return month as i32;
            }
        }

        11
    }

    /// ECMA-262 DateFromTime.
    pub(crate) fn date(self) -> i32 {
        let month = self.month();
        let leap = usize::from(self.in_leap_year());
        let month_offset = Self::MONTH_OFFSETS[leap][month as usize];

        self.day_within_year() - i32::from(month_offset) + 1
    }

    /// ECMA-262 WeekDay.
    pub(crate) fn week_day(self) -> i32 {
        (self.day() + 4.0).rem_euclid(7.0) as i32
    }

    /// ECMA-262 HourFromTime.
    ///
    /// The `+ 0.5` matches Flash's floating-point behavior. In particular,
    /// this reproduces the observed hour rollover at 8639999999999999.
    pub(crate) fn hours(self) -> i32 {
        (((self.0 + 0.5) / f64::from(Self::MS_PER_HOUR)).floor())
            .rem_euclid(f64::from(Self::HOURS_PER_DAY)) as i32
    }

    /// ECMA-262 MinFromTime.
    pub(crate) fn minutes(self) -> i32 {
        ((self.0 / f64::from(Self::MS_PER_MINUTE)).floor())
            .rem_euclid(f64::from(Self::MINUTES_PER_HOUR)) as i32
    }

    /// ECMA-262 SecFromTime.
    pub(crate) fn seconds(self) -> i32 {
        ((self.0 / f64::from(Self::MS_PER_SECOND)).floor())
            .rem_euclid(f64::from(Self::SECONDS_PER_MINUTE)) as i32
    }

    /// ECMA-262 msFromTime.
    pub(crate) fn milliseconds(self) -> i32 {
        self.0.rem_euclid(f64::from(Self::MS_PER_SECOND)) as i32
    }

    fn day_from_month(year: f64, month: f64) -> f64 {
        if !year.is_finite() || !month.is_finite() {
            return f64::NAN;
        }

        let year = Self::to_i32(year);
        let month = month as i32;

        if !(0..12).contains(&month) {
            return f64::NAN;
        }

        let leap = usize::from(Self::is_leap_year(year));
        let month_offset = Self::MONTH_OFFSETS[leap][month as usize];

        Self::day_from_year(f64::from(year)) + f64::from(month_offset)
    }

    /// ECMA-262 MakeTime.
    pub(crate) fn make_time(hours: f64, minutes: f64, seconds: f64, milliseconds: f64) -> f64 {
        if !hours.is_finite()
            || !minutes.is_finite()
            || !seconds.is_finite()
            || !milliseconds.is_finite()
        {
            return f64::NAN;
        }

        let hours = hours.trunc();
        let minutes = minutes.trunc();
        let seconds = seconds.trunc();
        let milliseconds = milliseconds.trunc();

        hours * f64::from(Self::MS_PER_HOUR)
            + minutes * f64::from(Self::MS_PER_MINUTE)
            + seconds * f64::from(Self::MS_PER_SECOND)
            + milliseconds
    }

    /// ECMA-262 MakeDay.
    pub(crate) fn make_day(year: f64, month: f64, date: f64) -> f64 {
        if !year.is_finite() || !month.is_finite() || !date.is_finite() {
            return f64::NAN;
        }

        let mut year = year.trunc();
        let month = month.trunc();
        let date = date.trunc();

        year += (month / 12.0).floor();
        let month = month.rem_euclid(12.0);

        Self::day_from_month(year, month) + date - 1.0
    }

    /// ECMA-262 MakeDate.
    pub(crate) fn make_date(day: f64, time: f64) -> Self {
        if !day.is_finite() || !time.is_finite() {
            return Self::INVALID;
        }

        Self(day * f64::from(Self::MS_PER_DAY) + time)
    }
}

#[cfg(test)]
mod tests {
    use super::Date;

    #[allow(clippy::too_many_arguments)]
    fn assert_fields(
        date: Date,
        year: i32,
        month: i32,
        day: i32,
        hour: i32,
        minute: i32,
        second: i32,
        millisecond: i32,
    ) {
        assert_eq!(date.year(), year);
        assert_eq!(date.month(), month);
        assert_eq!(date.date(), day);
        assert_eq!(date.hours(), hour);
        assert_eq!(date.minutes(), minute);
        assert_eq!(date.seconds(), second);
        assert_eq!(date.milliseconds(), millisecond);
    }

    #[test]
    fn time_clip_truncates_toward_zero() {
        assert_eq!(Date::from_millis_unclipped(5.9).clip().time(), 5.0);
        assert_eq!(Date::from_millis_unclipped(-5.9).clip().time(), -5.0);
        assert_eq!(Date::from_millis_unclipped(0.9).clip().time(), 0.0);
        assert_eq!(
            Date::from_millis_unclipped(-0.9).clip().time().to_bits(),
            0.0_f64.to_bits()
        );
    }

    #[test]
    fn time_clip_range() {
        assert_eq!(
            Date::from_millis_unclipped(-8_640_000_000_000_000.0)
                .clip()
                .time(),
            -8_640_000_000_000_000.0
        );
        assert_eq!(
            Date::from_millis_unclipped(8_640_000_000_000_000.0)
                .clip()
                .time(),
            8_640_000_000_000_000.0
        );

        assert!(
            Date::from_millis_unclipped(-8_640_000_000_000_001.0)
                .clip()
                .time()
                .is_nan()
        );
        assert!(
            Date::from_millis_unclipped(8_640_000_000_000_001.0)
                .clip()
                .time()
                .is_nan()
        );
    }

    #[test]
    fn flash_date_range_fields() {
        assert_fields(
            Date::from_millis_unclipped(-8_640_000_000_000_000.0),
            -271821,
            3,
            20,
            0,
            0,
            0,
            0,
        );

        assert_fields(
            Date::from_millis_unclipped(8_210_266_876_800_000.0),
            262143,
            0,
            1,
            0,
            0,
            0,
            0,
        );

        assert_fields(
            Date::from_millis_unclipped(8_300_000_000_000_000.0),
            264986,
            6,
            12,
            19,
            33,
            20,
            0,
        );

        assert_fields(
            Date::from_millis_unclipped(8_640_000_000_000_000.0),
            275760,
            8,
            13,
            0,
            0,
            0,
            0,
        );
    }

    #[test]
    fn flash_extreme_hour_rounding_quirk() {
        assert_fields(
            Date::from_millis_unclipped(8_639_999_999_999_998.0),
            275760,
            8,
            12,
            23,
            59,
            59,
            998,
        );

        assert_fields(
            Date::from_millis_unclipped(8_639_999_999_999_999.0),
            275760,
            8,
            12,
            0,
            59,
            59,
            999,
        );
    }

    #[test]
    fn make_time_truncates_fields_toward_zero() {
        assert_eq!(Date::make_time(1.9, 2.9, 3.9, 4.9), 3_723_004.0);

        assert_eq!(Date::make_time(-1.9, -2.9, -3.9, -4.9), -3_723_004.0);
    }

    #[test]
    fn make_date_rejects_non_finite_components() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(Date::make_date(value, 0.0).time().is_nan());
            assert!(Date::make_date(0.0, value).time().is_nan());
        }
    }

    #[test]
    fn day_within_year_uses_signed_conversion() {
        let date = Date::make_date(Date::make_day(2000.0, 0.0, 1e20), 0.0);
        assert_eq!(date.month(), 0);
        assert_eq!(date.date(), i32::MIN + 1);
    }

    #[test]
    fn make_day_truncates_and_normalizes() {
        let day = Date::make_day(2000.0, -1.9, 1.0);
        let date = Date::make_date(day, 0.0);

        assert_fields(date, 1999, 11, 1, 0, 0, 0, 0);

        let day = Date::make_day(2000.0, 0.0, -1.9);
        let date = Date::make_date(day, 0.0);

        assert_fields(date, 1999, 11, 30, 0, 0, 0, 0);
    }
}
