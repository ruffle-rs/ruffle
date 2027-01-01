use super::fontconfig;
use super::wine::WinePrefix;
use crate::flashplayer::config::FlashPlayerDefinition;
use anyhow::{Context, anyhow};
use ruffle_test_framework::test::Test;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::SystemTime;
use temp_dir::TempDir;

/// The time zone Flash Player runs in, regardless of the host's time zone.
///
/// It has to match the fixed offset Ruffle uses in tests, which is the one of
/// Nepal (+05:45, no DST), see `DeterministicLocaleBackend`.
const TIME_ZONE: &str = "Asia/Kathmandu";

#[derive(Debug)]
pub struct PlayerEnvironment {
    player: PathBuf,
    log_file: PathBuf,
    env: HashMap<&'static str, OsString>,
    // Dropped before the display, as it stops everything that runs in Wine.
    wine: Option<WinePrefix>,
    _display: Option<Xvfb>,
    _root: TempDir,
}

impl PlayerEnvironment {
    pub fn new(test: &Test, player: &FlashPlayerDefinition) -> Self {
        let mut config = "TraceOutputFileEnable=1\n".to_string();
        if test.options.log_warnings {
            config.push_str("ErrorReportingEnable=1\n");
        }

        // Automatically dismiss exception dialogs as they require user
        // interaction.
        config.push_str("SuppressDebuggerExceptionDialogs=1\n");

        let root = TempDir::new().unwrap();
        let display = player.xvfb.then(|| Xvfb::start().unwrap());
        let mut env = HashMap::from([
            ("HOME", root.path().into()),
            ("LC_ALL", "C".into()),
            ("TZ", TIME_ZONE.into()),
            // Some VDPAU drivers (e.g. NVIDIA's) kill Flash Player's X
            // connection on displays without DRI3, such as Xvfb. Flash Player
            // works fine without VDPAU, so don't load any driver.
            ("VDPAU_DRIVER", "none".into()),
        ]);
        if let Some(display) = &display {
            env.insert("DISPLAY", display.name.clone().into());
        }

        if player.wine {
            // TODO: Support device fonts in Wine. It keeps a list of fonts in
            //       the prefix, which is shared between runs.
            if !test.options.fonts.is_empty() {
                eprintln!(
                    "Device fonts of '{}' won't be available, as they aren't supported in Wine",
                    test.name
                );
            }
        } else if let Some(config) =
            fontconfig::create_config(test, player, &root.child("fontconfig")).unwrap()
        {
            env.insert("FONTCONFIG_FILE", config.into());
        }

        let wine = player
            .wine
            .then(|| WinePrefix::open(&player.wine_prefix, &env).unwrap());

        let (home, log_file) = if let Some(wine) = &wine {
            let player_data = wine.reset_player_data().unwrap();
            (
                wine.user_profile().unwrap(),
                player_data.join("Logs/flashlog.txt"),
            )
        } else {
            let log_file = root.child(".macromedia/Flash_Player/Logs/flashlog.txt");
            (root.path().to_owned(), log_file)
        };
        fs::write(home.join("mm.cfg"), config).unwrap();

        Self {
            player: player.path.clone(),
            log_file,
            env,
            wine,
            _display: display,
            _root: root,
        }
    }

    pub fn read_log(&self) -> String {
        let log = fs::read_to_string(self.log_file.clone()).unwrap();
        if self.wine.is_some() {
            // Windows players end lines with CRLF.
            log.replace("\r\n", "\n")
        } else {
            log
        }
    }

    pub fn log_file_last_modified(&self) -> Option<SystemTime> {
        self.log_file.metadata().and_then(|m| m.modified()).ok()
    }

    /// Creates a command running the player with the given SWF.
    pub fn command(&self, swf: &Path) -> Command {
        if let Some(wine) = &self.wine {
            return wine.command(&self.player, swf);
        }
        let mut command = Command::new(&self.player);
        command.arg(swf).envs(&self.env);
        command
    }
}

/// A virtual X server, so that Flash Player doesn't need the user's display.
#[derive(Debug)]
struct Xvfb {
    process: Child,
    name: String,
}

impl Xvfb {
    fn start() -> anyhow::Result<Self> {
        // `-displayfd 1` makes Xvfb pick a free display number and write it
        // to stdout once the server is ready to accept connections.
        let mut process = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "1920x1080x24"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Failed to start Xvfb, is it installed?")?;

        let mut line = String::new();
        BufReader::new(process.stdout.take().unwrap()).read_line(&mut line)?;
        let number = line.trim();
        if number.is_empty() {
            let status = process.wait()?;
            return Err(anyhow!(
                "Xvfb exited without reporting a display ({status})"
            ));
        }

        Ok(Self {
            name: format!(":{number}"),
            process,
        })
    }
}

impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
