//! Versions of Flash Player.

/// A version of Flash Player, in the format
/// `major.minor.build.internal_build`, e.g. 10.3.183.90, which
/// `Capabilities.version` reports as `10,3,183,90` (Adobe names the parts
/// `majorVersion,minorVersion,buildNumber,internalBuildNumber`).
///
/// A version written with fewer parts, e.g. `10.0.32`, stands for all
/// versions starting with those parts. It has to be converted to the first or
/// the last of them, depending on what it's used for, see
/// [`PlayerVersion::first_matching`] and [`PlayerVersion::last_matching`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

    /// Parses a version with one to four parts, returning the first version
    /// starting with them, e.g. 10.3.0.0 for `10.3`.
    ///
    /// Returns `None` if the version is invalid.
    pub const fn first_matching(version: &str) -> Option<Self> {
        Self::parse(version, Self::MIN)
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
}

#[cfg(test)]
mod tests {
    use super::PlayerVersion;

    #[test]
    fn first_matching() {
        let first = PlayerVersion::first_matching;
        assert_eq!(first("10"), Some(PlayerVersion::new(10, 0, 0, 0)));
        assert_eq!(first("10.3"), Some(PlayerVersion::new(10, 3, 0, 0)));
        assert_eq!(first("10.0.32"), Some(PlayerVersion::new(10, 0, 32, 0)));
        assert_eq!(
            first("10.3.183.90"),
            Some(PlayerVersion::new(10, 3, 183, 90))
        );
    }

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
    fn part_limits() {
        assert_eq!(
            PlayerVersion::first_matching("255.255.65535.65535"),
            Some(PlayerVersion::MAX)
        );
        for version in ["256", "10.256", "10.0.65536", "10.0.0.65536"] {
            assert_eq!(PlayerVersion::first_matching(version), None, "{version}");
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
            assert_eq!(PlayerVersion::first_matching(version), None, "{version:?}");
        }
    }
}
