use ruffle_core::{EmulatedPlatform, PlayerVersion};
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use std::path::PathBuf;

#[derive(Deserialize, Debug)]
pub struct FlashPlayerDefinition {
    /// Either a string, or an integer (major version) for backward compatibility.
    // TODO Remove support for integers in the future.
    #[serde(deserialize_with = "deserialize_version")]
    pub version: PlayerVersion,

    /// The player's executable, relative to the config file. An executable
    /// given by its name alone is looked up in `PATH`.
    pub path: PathBuf,

    /// Whether to run the player on a virtual display (Xvfb) instead of the
    /// current one. Only used on Linux.
    #[serde(default = "default_xvfb")]
    pub xvfb: bool,

    /// Whether to run the player using Wine, for Windows executables, which
    /// makes it a player for Windows. Running players using Wine is only
    /// supported on Linux.
    #[serde(default)]
    pub wine: bool,

    /// The Wine prefix to run the player in, when using Wine, relative to the
    /// config file.
    #[serde(default = "default_wine_prefix")]
    pub wine_prefix: PathBuf,
}

impl FlashPlayerDefinition {
    /// The platform the player is for, which follows from how it runs.
    pub fn platform(&self) -> EmulatedPlatform {
        if self.wine {
            EmulatedPlatform::Windows
        } else {
            cfg_select! {
                target_os = "windows" => { EmulatedPlatform::Windows }
                target_os = "macos" => { EmulatedPlatform::Macos }
                // Other systems can only run Flash Player for Linux.
                _ => { EmulatedPlatform::Linux }
            }
        }
    }
}

fn deserialize_version<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<PlayerVersion, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged, expecting = "expected an integer or a string")]
    enum Version {
        Major(u8),
        String(String),
    }

    match Version::deserialize(deserializer)? {
        Version::Major(major) => Ok(PlayerVersion::last_of_major(major)),
        Version::String(version) => PlayerVersion::last_matching(&version)
            .ok_or_else(|| D::Error::custom(format!("invalid player version {version:?}"))),
    }
}

fn default_xvfb() -> bool {
    true
}

/// A dedicated prefix in the target directory, shared by all players. It's
/// reused between runs, as creating a prefix takes a while.
fn default_wine_prefix() -> PathBuf {
    std::env::var_os("FLASH_PLAYERS_WINE_PREFIX")
        .expect("FLASH_PLAYERS_WINE_PREFIX environment variable must be set")
        .into()
}

#[derive(Deserialize, Debug, Default)]
#[serde(default)]
pub struct FlashHarnessConfig {
    pub players: Vec<FlashPlayerDefinition>,
}

static CONFIG_TEMPLATE: &str = r#"# To use `cargo testutils` to execute tests within Flash Player, download some flash players (ensure it's the debug version!) and list them below as shown in the commented out examples.
# (hint: there's a whole bunch on archive.org, e.g. https://archive.org/details/Adobe_Flash_Player_Complete_Collection)

# [[players]]
# version = "32"
# path = "/path/to/a/flashplayer/debugger"
# On Linux, the player runs on a virtual display (Xvfb) by default.
# Set this to false to use the current display instead.
# xvfb = false

# [[players]]
# version = "32"
# path = "/path/to/flashplayer_sa_debug.exe"
# On Linux, Windows players can be run using Wine.
# wine = true
# Windows players share a dedicated Wine prefix in the target directory by
# default. Don't use a prefix that other Wine programs run in, as each test
# stops all Wine processes in the prefix and removes the data saved by Flash
# Player.
# wine_prefix = "/path/to/a/wine/prefix"

# [[players]]
# version = "11.1"
# path = "/path/to/another/flashplayer"
"#;

impl FlashHarnessConfig {
    pub fn load() -> anyhow::Result<Self> {
        let path: PathBuf = std::env::var("FLASH_PLAYERS_TEST_CONFIG")
            .expect("FLASH_PLAYERS_TEST_CONFIG environment variable must be set")
            .into();
        if !path.is_file() {
            std::fs::write(path.clone(), CONFIG_TEMPLATE)?;
        }
        let mut config: Self = toml::from_str(&std::fs::read_to_string(&path)?)?;
        if config.players.is_empty() {
            return Err(anyhow::anyhow!(
                "No Flash Player executables have been configured (please edit {})",
                path.display()
            ));
        }
        if let Some(config_dir) = path.parent() {
            for player in &mut config.players {
                // Keep names alone, so that they're looked up in `PATH`.
                if player.path.components().count() > 1 {
                    player.path = config_dir.join(&player.path);
                }
                player.wine_prefix = config_dir.join(&player.wine_prefix);
            }
        }
        Ok(config)
    }

    /// Returns the first player with the given version, and platform if given.
    pub fn get_player(
        &self,
        version: PlayerVersion,
        platform: Option<EmulatedPlatform>,
    ) -> Option<&FlashPlayerDefinition> {
        self.players.iter().find(|player| {
            player.version == version && platform.is_none_or(|p| player.platform() == p)
        })
    }
}
