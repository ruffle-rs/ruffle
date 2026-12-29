use crate::backend::ui::{LanguageIdentifier, US_ENGLISH};
use std::str::FromStr;
use thiserror::Error;

/// The locale of the emulated system, e.g. `ja-JP`. The default is `en-US`.
///
/// In Flash Player, it affects e.g. the string functions in SWF 5 and older.
/// It's separate from the language of the user interface, see
/// [`UiBackend::language`](crate::backend::ui::UiBackend::language).
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "String"))]
pub struct SystemLocale(LanguageIdentifier);

impl Default for SystemLocale {
    fn default() -> Self {
        Self(US_ENGLISH.clone())
    }
}

impl FromStr for SystemLocale {
    type Err = InvalidSystemLocale;

    fn from_str(locale: &str) -> Result<Self, Self::Err> {
        locale.parse().map(Self).map_err(InvalidSystemLocale)
    }
}

impl TryFrom<String> for SystemLocale {
    type Error = <Self as FromStr>::Err;

    fn try_from(locale: String) -> Result<Self, Self::Error> {
        locale.parse()
    }
}

#[derive(Debug, Error)]
#[error("Invalid system locale")]
pub struct InvalidSystemLocale(#[source] <LanguageIdentifier as FromStr>::Err);
