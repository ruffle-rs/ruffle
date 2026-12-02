use chrono::{DateTime, Duration, FixedOffset, Local, Offset, TimeZone, Utc};
use std::cell::Cell;

/// Provides locale-specific environment data.
pub trait LocaleBackend {
    fn get_current_date_time(&self) -> DateTime<Utc>;

    fn get_timezone(&self) -> FixedOffset;
}

/// Reads the current date/time and timezone from the host system.
pub struct DefaultLocaleBackend {}

impl DefaultLocaleBackend {
    pub fn new() -> Self {
        Self {}
    }
}

impl LocaleBackend for DefaultLocaleBackend {
    fn get_current_date_time(&self) -> DateTime<Utc> {
        Utc::now()
    }

    fn get_timezone(&self) -> FixedOffset {
        Local::now().offset().fix()
    }
}

impl Default for DefaultLocaleBackend {
    fn default() -> Self {
        DefaultLocaleBackend::new()
    }
}

/// A `LocaleBackend` with a deterministic date/time and timezone.
///
/// The clock is fixed by default but can be configured to advance by a fixed
/// amount each time it is read.
pub struct DeterministicLocaleBackend {
    date_time: DateTime<FixedOffset>,
    elapsed_milliseconds: Option<Cell<i64>>,
}

impl DeterministicLocaleBackend {
    pub fn new(date_time: DateTime<FixedOffset>) -> Self {
        Self {
            date_time,
            elapsed_milliseconds: None,
        }
    }

    /// Make the clock advance by one millisecond each time the current time is read.
    ///
    /// This allows code that polls the clock to make progress without depending on
    /// the host system's wall clock.
    pub fn with_time_progression(mut self) -> Self {
        self.elapsed_milliseconds = Some(Cell::new(0));
        self
    }
}

impl LocaleBackend for DeterministicLocaleBackend {
    fn get_current_date_time(&self) -> DateTime<Utc> {
        let elapsed_milliseconds = if let Some(elapsed_milliseconds) = &self.elapsed_milliseconds {
            let elapsed = elapsed_milliseconds.get();
            elapsed_milliseconds.set(elapsed.saturating_add(1));
            elapsed
        } else {
            0
        };

        (self.date_time + Duration::milliseconds(elapsed_milliseconds)).into()
    }

    fn get_timezone(&self) -> FixedOffset {
        *self.date_time.offset()
    }
}

impl Default for DeterministicLocaleBackend {
    fn default() -> Self {
        // Emulates being in Nepal with a local time of 2001-02-03 at 04:05:06.
        // Nepal has a timezone offset of +5:45, and has never used DST.
        // This makes it an ideal candidate for fixed tests.
        Self::new(
            FixedOffset::east_opt(20700)
                .expect("Unambiguous mock timezone")
                .with_ymd_and_hms(2001, 2, 3, 4, 5, 6)
                .single()
                .expect("Unambiguous mock time"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_locale_time_progression_is_opt_in_and_repeatable() {
        let fixed = DeterministicLocaleBackend::default();
        let fixed_time = fixed.get_current_date_time();
        assert_eq!(fixed.get_current_date_time(), fixed_time);

        let advancing = DeterministicLocaleBackend::default().with_time_progression();
        let another_advancing = DeterministicLocaleBackend::default().with_time_progression();
        let first_time = advancing.get_current_date_time();
        assert_eq!(another_advancing.get_current_date_time(), first_time);

        let mut last_time = first_time;
        for _ in 0..500 {
            last_time = advancing.get_current_date_time();
            assert_eq!(another_advancing.get_current_date_time(), last_time);
        }
        assert_eq!(
            last_time.timestamp_millis() - first_time.timestamp_millis(),
            500
        );
    }
}
