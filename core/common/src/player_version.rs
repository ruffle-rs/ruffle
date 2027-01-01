//! Versions of Flash Player.

use crate::fp;
use gc_arena::Collect;
use std::cmp::Ordering;
use std::fmt;

/// Versions of Flash Player that added support for a new SWF version, with that
/// SWF version, from the oldest to the newest.
///
/// See <https://github.com/ruffle-rs/ruffle/wiki/SWF-version-chart>.
const MAX_SWF_VERSIONS: &[(PlayerVersionPrefix, u8)] = &[
    (fp!("1"), 1),
    (fp!("2"), 2),
    (fp!("3"), 3),
    (fp!("4"), 4),
    (fp!("5"), 5),
    (fp!("6"), 6),
    (fp!("7"), 7),
    (fp!("8"), 8),
    (fp!("9"), 9),
    (fp!("10.0"), 10),
    (fp!("10.2"), 11),
    (fp!("10.3"), 12),
    (fp!("11.0"), 13),
    (fp!("11.1"), 14),
    (fp!("11.2"), 15),
    (fp!("11.3"), 16),
    (fp!("11.4"), 17),
    (fp!("11.5"), 18),
    (fp!("11.6"), 19),
    (fp!("11.7"), 20),
    (fp!("11.8"), 21),
    (fp!("11.9"), 22),
    (fp!("12"), 23),
    (fp!("13"), 24),
    (fp!("14"), 25),
    (fp!("15"), 26),
    (fp!("16"), 27),
    (fp!("17"), 28),
    (fp!("18"), 29),
    (fp!("19"), 30),
    (fp!("20"), 31),
    (fp!("21"), 32),
    (fp!("22"), 33),
    (fp!("23"), 34),
    (fp!("24"), 35),
    (fp!("25"), 36),
    (fp!("26"), 37),
    (fp!("27"), 38),
    (fp!("28"), 39),
    (fp!("29"), 40),
    (fp!("30"), 41),
    (fp!("31"), 42),
    (fp!("32"), 43),
    // The chart ends here, so don't limit newer versions.
    (fp!("33"), u8::MAX),
];

/// A version of Flash Player, in the format
/// `major.minor.build.internal_build`, e.g. 10.3.183.90, which
/// `Capabilities.version` reports as `10,3,183,90` (Adobe names the parts
/// `majorVersion,minorVersion,buildNumber,internalBuildNumber`).
///
/// A version written with fewer parts, e.g. `10.0.32`, stands for all
/// versions starting with those parts, see [`PlayerVersionPrefix`]. Emulating
/// such a version means emulating the last of them, see
/// [`PlayerVersion::last_matching`].
///
/// To check the version, compare it with [`fp!`](crate::fp!).
#[derive(Clone, Collect, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[collect(require_static)]
pub struct PlayerVersion {
    pub major: u8,
    pub minor: u8,
    pub build: u16,
    pub internal_build: u16,
}

impl PlayerVersion {
    /// The lowest possible version.
    pub const MIN: Self = Self::new(0, 0, 0, 0);

    /// The highest possible version.
    pub const MAX: Self = Self::new(u8::MAX, u8::MAX, u16::MAX, u16::MAX);

    pub const fn new(major: u8, minor: u8, build: u16, internal_build: u16) -> Self {
        Self {
            major,
            minor,
            build,
            internal_build,
        }
    }

    /// The last version with the given major version, i.e. later than any
    /// other version starting with `major`.
    pub const fn last_of_major(major: u8) -> Self {
        Self { major, ..Self::MAX }
    }

    /// Parses a version with one to four parts, returning the last version
    /// starting with them, i.e. later than any other version starting with
    /// them.
    ///
    /// Returns `None` if the version is invalid.
    pub const fn last_matching(version: &str) -> Option<Self> {
        Self::parse(version, Self::MAX)
    }

    /// Parses a version, taking the parts it doesn't have from `result`.
    ///
    /// This is a loop over bytes, because it has to work in constants.
    const fn parse(version: &str, mut result: Self) -> Option<Self> {
        let version = version.as_bytes();
        let mut pos = 0;
        let mut part = 0;

        loop {
            let start = pos;
            let mut value: u32 = 0;
            while pos < version.len() && version[pos].is_ascii_digit() {
                value = value * 10 + (version[pos] - b'0') as u32;
                if value > u16::MAX as u32 {
                    return None;
                }
                pos += 1;
            }
            if pos == start {
                return None;
            }

            match part {
                0 | 1 if value > u8::MAX as u32 => return None,
                0 => result.major = value as u8,
                1 => result.minor = value as u8,
                2 => result.build = value as u16,
                3 => result.internal_build = value as u16,
                _ => return None,
            }
            part += 1;

            if pos == version.len() {
                return Some(result);
            }
            if version[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
    }

    /// Whether this is the last version with its major version, i.e. only the
    /// major version is known.
    pub fn is_last_of_major(self) -> bool {
        self == Self::last_of_major(self.major)
    }

    /// The newest SWF version supported by this version of Flash Player.
    pub fn max_swf_version(self) -> u8 {
        MAX_SWF_VERSIONS
            .iter()
            .rev()
            .find(|(player_version, _)| self >= *player_version)
            .map_or(0, |(_, swf_version)| *swf_version)
    }

    /// Formats the version the way Flash Player reports it, e.g.
    /// `10,3,183,90`.
    ///
    /// Parts that aren't known, because the version comes from
    /// [`PlayerVersion::last_matching`], are reported as 0, e.g. `10,0,0,0`
    /// for `10`.
    pub fn to_reported_string(self) -> String {
        let mut parts = [0; 4];
        let known = self.known_parts();
        parts[..known].copy_from_slice(&self.parts()[..known]);
        let [major, minor, build, internal_build] = parts;
        format!("{major},{minor},{build},{internal_build}")
    }

    fn parts(self) -> [u16; 4] {
        [
            self.major.into(),
            self.minor.into(),
            self.build,
            self.internal_build,
        ]
    }

    /// The number of parts left without the trailing ones that have the
    /// highest value, which are those that [`PlayerVersion::last_matching`]
    /// fills in.
    fn known_parts(self) -> usize {
        if self.internal_build != u16::MAX {
            4
        } else if self.build != u16::MAX {
            3
        } else if self.minor != u8::MAX {
            2
        } else {
            1
        }
    }
}

/// All versions of Flash Player starting with the given one to four parts, e.g.
/// `10.3` stands for every 10.3 release.
///
/// A [`PlayerVersion`] is equal to a prefix when it starts with it, and it's
/// lower or greater when it's before or after all versions starting with it.
/// For example, `<= 10` includes 10.3, `>= 10.3` includes the first 10.3
/// release, and `> 10` starts at 11.0.
///
/// Usually created using [`fp!`](crate::fp!).
#[derive(Clone, Copy, Debug)]
pub struct PlayerVersionPrefix {
    first: PlayerVersion,
    last: PlayerVersion,
}

impl PlayerVersionPrefix {
    /// Parses a version with one to four parts.
    ///
    /// Returns `None` if the version is invalid.
    pub const fn parse(version: &str) -> Option<Self> {
        match (
            PlayerVersion::parse(version, PlayerVersion::MIN),
            PlayerVersion::parse(version, PlayerVersion::MAX),
        ) {
            (Some(first), Some(last)) => Some(Self { first, last }),
            _ => None,
        }
    }
}

impl PartialEq<PlayerVersionPrefix> for PlayerVersion {
    fn eq(&self, other: &PlayerVersionPrefix) -> bool {
        other.first <= *self && *self <= other.last
    }
}

impl PartialOrd<PlayerVersionPrefix> for PlayerVersion {
    fn partial_cmp(&self, other: &PlayerVersionPrefix) -> Option<Ordering> {
        Some(if *self < other.first {
            Ordering::Less
        } else if *self > other.last {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    }
}

/// Creates a [`PlayerVersionPrefix`](crate::player_version::PlayerVersionPrefix)
/// to compare a [`PlayerVersion`](crate::player_version::PlayerVersion) with,
/// e.g. `version >= fp!("10.3")`.
///
/// The version is parsed at compile time, so an invalid one is a compile error.
#[macro_export]
macro_rules! fp {
    ($version:literal) => {
        const {
            $crate::player_version::PlayerVersionPrefix::parse($version)
                .expect("invalid player version")
        }
    };
}

/// Formats the version so that [`PlayerVersion::last_matching`] parses it back
/// to the same version, without the parts it would fill in, e.g. `10.3`.
impl fmt::Display for PlayerVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, part) in self.parts()[..self.known_parts()].iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            write!(f, "{part}")?;
        }
        Ok(())
    }
}

/// Deserializes the version from a string, using
/// [`PlayerVersion::last_matching`].
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for PlayerVersion {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let version = String::deserialize(deserializer)?;
        Self::last_matching(&version)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid player version {version:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::PlayerVersion;

    #[test]
    fn last_matching() {
        let last = PlayerVersion::last_matching;
        assert_eq!(last("10"), Some(PlayerVersion::last_of_major(10)));
        assert_eq!(
            last("10.0.32"),
            Some(PlayerVersion::new(10, 0, 32, u16::MAX))
        );
        assert_eq!(
            last("10.3.183.90"),
            Some(PlayerVersion::new(10, 3, 183, 90))
        );
    }

    #[test]
    fn max_swf_version() {
        for (version, swf_version) in [
            ("8", 8),
            ("9", 9),
            ("10.0", 10),
            ("10.1", 10),
            ("10.2", 11),
            ("10.3", 12),
            ("10", 12),
            ("11.0", 13),
            ("11.4", 17),
            ("11.9", 22),
            ("11", 22),
            ("12", 23),
            ("32", 43),
        ] {
            assert_eq!(
                PlayerVersion::last_matching(version)
                    .unwrap()
                    .max_swf_version(),
                swf_version,
                "{version}"
            );
        }
    }

    #[test]
    fn compare_with_prefix() {
        let version = PlayerVersion::new(10, 3, 183, 90);

        for prefix in [fp!("10"), fp!("10.3"), fp!("10.3.183"), fp!("10.3.183.90")] {
            assert!(version == prefix, "{prefix:?}");
            assert!(version <= prefix, "{prefix:?}");
            assert!(version >= prefix, "{prefix:?}");
            assert!(!(version < prefix), "{prefix:?}");
            assert!(!(version > prefix), "{prefix:?}");
        }

        for prefix in [fp!("9"), fp!("10.2"), fp!("10.3.182"), fp!("10.3.183.89")] {
            assert!(version > prefix, "{prefix:?}");
            assert!(version != prefix, "{prefix:?}");
        }

        for prefix in [fp!("11"), fp!("10.4"), fp!("10.3.184"), fp!("10.3.183.91")] {
            assert!(version < prefix, "{prefix:?}");
            assert!(version != prefix, "{prefix:?}");
        }
    }

    #[test]
    fn compare_last_of_major_with_prefix() {
        let version = PlayerVersion::last_of_major(10);
        assert!(version == fp!("10"));
        assert!(version > fp!("10.3"));
        assert!(version < fp!("11"));
        assert!(version < fp!("11.0"));
    }

    #[test]
    fn display() {
        for version in ["10", "10.0", "10.3", "10.0.32", "10.3.183.90", "255"] {
            let parsed = PlayerVersion::last_matching(version).unwrap();
            assert_eq!(parsed.to_string(), version);
        }
        assert_eq!(PlayerVersion::MIN.to_string(), "0.0.0.0");
    }

    #[test]
    fn reported_string() {
        for (version, reported) in [
            ("10", "10,0,0,0"),
            ("10.3", "10,3,0,0"),
            ("10.0.32", "10,0,32,0"),
            ("10.3.183.90", "10,3,183,90"),
        ] {
            let parsed = PlayerVersion::last_matching(version).unwrap();
            assert_eq!(parsed.to_reported_string(), reported);
        }
    }

    #[test]
    fn part_limits() {
        assert_eq!(
            PlayerVersion::last_matching("255.255.65535.65535"),
            Some(PlayerVersion::MAX)
        );
        for version in ["256", "10.256", "10.0.65536", "10.0.0.65536"] {
            assert_eq!(PlayerVersion::last_matching(version), None, "{version}");
        }
    }

    #[test]
    fn invalid() {
        for version in [
            "",
            ".",
            "10.",
            ".10",
            "10..32",
            "10,3",
            "+10",
            "10.x",
            " 10",
            "1.2.3.4.5",
            "1.2.3.4.",
        ] {
            assert_eq!(PlayerVersion::last_matching(version), None, "{version:?}");
        }
    }
}
