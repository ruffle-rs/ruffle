mod read;
mod write;

pub mod storage;

use crate::backends::DeviceFontRenderer;
use crate::cli::{GameModePreference, OpenUrlMode, Opt};
use crate::gui::ThemePreference;
use crate::log::FilenamePattern;
use crate::preferences::read::read_preferences;
use crate::preferences::write::PreferencesWriter;
use anyhow::{Context, Error};
use ruffle_core::backend::ui::US_ENGLISH;
use ruffle_frontend_utils::bookmarks::{Bookmarks, BookmarksWriter, read_bookmarks};
use ruffle_frontend_utils::parse::DocumentHolder;
use ruffle_frontend_utils::recents::{Recents, RecentsWriter, read_recents};
use ruffle_render_wgpu::clap::{GraphicsBackend, PowerPreference};
use std::sync::{Arc, Mutex};
use sys_locale::get_locale;
use tokio::sync::broadcast;
use tokio::sync::broadcast::{Receiver, Sender};
use unic_langid::{LanguageIdentifier, langid};

/// The preferences that relate to the application itself.
///
/// This structure is safe to clone, internally it holds an Arc to any mutable properties.
///
/// The general priority order for preferences should look as follows, where top is "highest priority":
/// - User-selected movie-specific setting (if applicable, such as through Open Advanced)
/// - Movie-specific settings (if applicable and we implement this, stored on disk)
/// - CLI (if applicable)
/// - Persisted preferences (if applicable, saved to toml)
/// - Ruffle defaults
#[derive(Clone)]
pub struct GlobalPreferences {
    /// As the CLI holds properties ranging from initial movie settings (ie url),
    /// to application itself (ie render backend),
    /// this field is available for checking where needed.
    // TODO: This should really not be public and we should split up CLI somehow,
    // or make it all getters in here?
    pub cli: Opt,

    /// The actual, mutable user preferences that are persisted to disk.
    preferences: Arc<Mutex<DocumentHolder<SavedGlobalPreferences>>>,

    bookmarks: Arc<Mutex<DocumentHolder<Bookmarks>>>,

    recents: Arc<Mutex<DocumentHolder<Recents>>>,

    watchers: GlobalPreferencesWatchers,
}

impl GlobalPreferences {
    pub fn load(cli: Opt) -> Result<Self, Error> {
        std::fs::create_dir_all(&cli.config).context("Failed to create configuration directory")?;
        let preferences_path = cli.config.join("preferences.toml");
        let preferences = if preferences_path.exists() {
            let contents = std::fs::read_to_string(&preferences_path)
                .context("Failed to read saved preferences")?;
            let result = read_preferences(&contents);
            for warning in result.warnings {
                // TODO: A way to display warnings to users, generally
                tracing::warn!("{warning}");
            }
            result.result
        } else {
            Default::default()
        };

        let bookmarks_path = cli.config.join("bookmarks.toml");
        let bookmarks = if bookmarks_path.exists() {
            let contents = std::fs::read_to_string(&bookmarks_path)
                .context("Failed to read saved bookmarks")?;
            let result = read_bookmarks(&contents);
            for warning in result.warnings {
                tracing::warn!("{warning}");
            }
            result.result
        } else {
            Default::default()
        };

        let recents_path = cli.config.join("recents.toml");
        let recents = if recents_path.exists() {
            let contents =
                std::fs::read_to_string(&recents_path).context("Failed to read saved recents")?;
            let result = read_recents(&contents);
            for warning in result.warnings {
                tracing::warn!("{warning}");
            }
            result.result
        } else {
            Default::default()
        };

        Ok(Self {
            cli,
            preferences: Arc::new(Mutex::new(preferences)),
            bookmarks: Arc::new(Mutex::new(bookmarks)),
            recents: Arc::new(Mutex::new(recents)),
            watchers: Default::default(),
        })
    }

    pub fn graphics_backends(&self) -> GraphicsBackend {
        self.cli.graphics.unwrap_or_else(|| {
            self.preferences
                .lock()
                .expect("Preferences is not reentrant")
                .graphics_backend
        })
    }

    pub fn graphics_power_preference(&self) -> PowerPreference {
        self.cli.power.unwrap_or_else(|| {
            self.preferences
                .lock()
                .expect("Preferences is not reentrant")
                .graphics_power_preference
        })
    }

    pub fn gamemode_preference(&self) -> GameModePreference {
        self.cli.gamemode.unwrap_or_else(|| {
            self.preferences
                .lock()
                .expect("Non-poisoned preferences")
                .gamemode_preference
        })
    }

    pub fn language(&self) -> LanguageIdentifier {
        self.preferences
            .lock()
            .expect("Preferences is not reentrant")
            .language
            .clone()
    }

    pub fn output_device_name(&self) -> Option<String> {
        self.preferences
            .lock()
            .expect("Preferences is not reentrant")
            .output_device
            .clone()
    }

    pub fn mute(&self) -> bool {
        self.preferences
            .lock()
            .expect("Preferences is not reentrant")
            .mute
    }

    pub fn preferred_volume(&self) -> f32 {
        self.cli.volume.unwrap_or_else(|| {
            self.preferences
                .lock()
                .expect("Preferences is not reentrant")
                .volume
        })
    }

    pub fn openh264_enabled(&self) -> bool {
        self.preferences
            .lock()
            .expect("Preferences is not reentrant")
            .enable_openh264
    }

    pub fn log_filename_pattern(&self) -> FilenamePattern {
        self.preferences
            .lock()
            .expect("Preferences is not reentrant")
            .log
            .filename_pattern
    }

    pub fn bookmarks(&self, fun: impl FnOnce(&Bookmarks)) {
        fun(&self.bookmarks.lock().expect("Bookmarks is not reentrant"))
    }

    pub fn have_bookmarks(&self) -> bool {
        let bookmarks = &self.bookmarks.lock().expect("Bookmarks is not reentrant");

        !bookmarks.is_empty() && !bookmarks.iter().all(|x| x.is_invalid())
    }

    pub fn storage_backend(&self) -> storage::StorageBackend {
        self.cli.storage.unwrap_or_else(|| {
            self.preferences
                .lock()
                .expect("Preferences is not reentrant")
                .storage
                .backend
        })
    }

    pub fn recent_limit(&self) -> usize {
        self.preferences
            .lock()
            .expect("Preferences is not reentrant")
            .recent_limit
    }

    pub fn theme_preference(&self) -> ThemePreference {
        self.preferences
            .lock()
            .expect("Non-poisoned preferences")
            .theme_preference
    }

    pub fn theme_preference_watcher(&self) -> Receiver<ThemePreference> {
        self.watchers.theme_preference_watcher.subscribe()
    }

    pub fn open_url_mode(&self) -> OpenUrlMode {
        self.cli.open_url_mode.unwrap_or_else(|| {
            self.preferences
                .lock()
                .expect("Non-poisoned preferences")
                .open_url_mode
        })
    }

    pub fn ime_enabled(&self) -> Option<bool> {
        self.preferences
            .lock()
            .expect("Non-poisoned preferences")
            .ime_enabled
    }

    pub fn device_font_renderer(&self) -> Option<DeviceFontRenderer> {
        self.preferences
            .lock()
            .expect("Non-poisoned preferences")
            .device_font_renderer
    }

    pub fn recents<R>(&self, fun: impl FnOnce(&Recents) -> R) -> R {
        fun(&self.recents.lock().expect("Recents is not reentrant"))
    }

    pub fn write_preferences(&self, fun: impl FnOnce(&mut PreferencesWriter)) -> Result<(), Error> {
        let mut preferences = self
            .preferences
            .lock()
            .expect("Preferences is not reentrant");

        let mut writer = PreferencesWriter::new(&mut preferences);
        writer.set_watchers(&self.watchers);
        fun(&mut writer);

        let serialized = preferences.serialize();
        std::fs::write(self.cli.config.join("preferences.toml"), serialized)
            .context("Could not write preferences to disk")
    }

    pub fn write_bookmarks(&self, fun: impl FnOnce(&mut BookmarksWriter)) -> Result<(), Error> {
        let mut bookmarks = self.bookmarks.lock().expect("Bookmarks is not reentrant");

        let mut writer = BookmarksWriter::new(&mut bookmarks);
        fun(&mut writer);

        let serialized = bookmarks.serialize();
        std::fs::write(self.cli.config.join("bookmarks.toml"), serialized)
            .context("Could not write bookmarks to disk")
    }

    pub fn write_recents(&self, fun: impl FnOnce(&mut RecentsWriter)) -> Result<(), Error> {
        let mut recents = self.recents.lock().expect("Recents is not reentrant");

        let mut writer = RecentsWriter::new(&mut recents);
        fun(&mut writer);

        let serialized = recents.serialize();
        std::fs::write(self.cli.config.join("recents.toml"), serialized)
            .context("Could not write recents to disk")
    }
}

#[derive(PartialEq, Debug)]
pub struct SavedGlobalPreferences {
    pub graphics_backend: GraphicsBackend,
    pub graphics_power_preference: PowerPreference,
    pub gamemode_preference: GameModePreference,
    pub language: LanguageIdentifier,
    pub output_device: Option<String>,
    pub mute: bool,
    pub volume: f32,
    pub enable_openh264: bool,
    pub recent_limit: usize,
    pub log: LogPreferences,
    pub storage: StoragePreferences,
    pub theme_preference: ThemePreference,
    pub open_url_mode: OpenUrlMode,
    pub ime_enabled: Option<bool>,
    pub device_font_renderer: Option<DeviceFontRenderer>,
}

/// Normalizes Chinese locale tags reported by OS APIs (e.g. `zh-Hans`, `zh-Hant`,
/// `zh-Hans-CN`, `zh-SG`, `zh-HK`) to the bundled Fluent locale identifiers
/// (`zh-CN` / `zh-TW`). Non-Chinese, missing, or unparseable tags fall back to `en-US`.
fn normalize_locale(raw: Option<String>) -> LanguageIdentifier {
    let parsed: LanguageIdentifier = match raw.and_then(|l| l.parse().ok()) {
        Some(locale) => locale,
        None => return US_ENGLISH.clone(),
    };
    if parsed.language.as_str() == "zh" {
        let is_traditional = parsed.script.as_ref().is_some_and(|s| s.as_str() == "Hant")
            || parsed
                .region
                .as_ref()
                .is_some_and(|r| matches!(r.as_str(), "TW" | "HK" | "MO"));
        if is_traditional {
            langid!("zh-TW")
        } else {
            langid!("zh-CN")
        }
    } else {
        parsed
    }
}

impl Default for SavedGlobalPreferences {
    fn default() -> Self {
        let locale = normalize_locale(get_locale());

        Self {
            graphics_backend: Default::default(),
            graphics_power_preference: Default::default(),
            gamemode_preference: Default::default(),
            language: locale,
            output_device: None,
            mute: false,
            volume: 1.0,
            enable_openh264: true,
            recent_limit: 10,
            log: Default::default(),
            storage: Default::default(),
            theme_preference: Default::default(),
            open_url_mode: Default::default(),
            ime_enabled: None,
            device_font_renderer: None,
        }
    }
}

#[derive(PartialEq, Debug, Default)]
pub struct LogPreferences {
    pub filename_pattern: FilenamePattern,
}

#[derive(PartialEq, Debug, Default)]
pub struct StoragePreferences {
    pub backend: storage::StorageBackend,
}

#[derive(Clone)]
pub struct GlobalPreferencesWatchers {
    theme_preference_watcher: Arc<Sender<ThemePreference>>,
}

impl Default for GlobalPreferencesWatchers {
    fn default() -> Self {
        Self {
            theme_preference_watcher: Arc::new(broadcast::channel(1).0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_locale;
    use unic_langid::langid;

    #[test]
    fn normalizes_chinese_locale_variants() {
        assert_eq!(normalize_locale(Some("zh-Hans".into())), langid!("zh-CN"));
        assert_eq!(
            normalize_locale(Some("zh-Hans-CN".into())),
            langid!("zh-CN")
        );
        assert_eq!(normalize_locale(Some("zh-SG".into())), langid!("zh-CN"));
        assert_eq!(normalize_locale(Some("zh".into())), langid!("zh-CN"));
        assert_eq!(normalize_locale(Some("zh-Hant".into())), langid!("zh-TW"));
        assert_eq!(normalize_locale(Some("zh-HK".into())), langid!("zh-TW"));
        assert_eq!(normalize_locale(Some("zh-MO".into())), langid!("zh-TW"));
        assert_eq!(normalize_locale(Some("zh-TW".into())), langid!("zh-TW"));
    }

    #[test]
    fn preserves_non_chinese_and_defaults_to_en_us() {
        assert_eq!(normalize_locale(Some("ja-JP".into())), langid!("ja-JP"));
        assert_eq!(normalize_locale(Some("en-GB".into())), langid!("en-GB"));
        assert_eq!(normalize_locale(None), langid!("en-US"));
        assert_eq!(normalize_locale(Some("???".into())), langid!("en-US"));
    }
}
