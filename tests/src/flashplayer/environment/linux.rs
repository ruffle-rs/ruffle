use crate::flashplayer::config::FlashPlayerDefinition;
use anyhow::{Context, anyhow};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::SystemTime;
use temp_dir::TempDir;

#[derive(Debug)]
pub struct PlayerEnvironment {
    root: TempDir,
    player: PathBuf,
    log_file: PathBuf,
    display: Option<Xvfb>,
    wine_prefix: Option<PathBuf>,
    _wine_lock: Option<fs::File>,
}

impl PlayerEnvironment {
    pub fn new(log_warnings: bool, player: &FlashPlayerDefinition) -> Self {
        let mut mm_cfg = "TraceOutputFileEnable=1\n".to_string();
        if log_warnings {
            mm_cfg.push_str("ErrorReportingEnable=1\n");
        }

        // Automatically dismiss exception dialogs as they require user
        // interaction.
        mm_cfg.push_str("SuppressDebuggerExceptionDialogs=1\n");

        let mut environment = Self {
            root: TempDir::new().unwrap(),
            player: player.path.clone(),
            log_file: PathBuf::new(),
            display: player.xvfb.then(|| Xvfb::start().unwrap()),
            wine_prefix: player.wine.then(|| player.wine_prefix.clone()),
            _wine_lock: player
                .wine
                .then(|| lock_wine_prefix(&player.wine_prefix).unwrap()),
        };

        let (home, log_file) = if environment.wine_prefix.is_some() {
            environment.init_wine_prefix().unwrap();
            let profile = environment.wine_user_profile().unwrap();
            let log_file =
                profile.join("AppData/Roaming/Macromedia/Flash Player/Logs/flashlog.txt");
            (profile, log_file)
        } else {
            let home = environment.root.path().to_owned();
            let log_file = home.join(".macromedia/Flash_Player/Logs/flashlog.txt");
            (home, log_file)
        };
        fs::write(home.join("mm.cfg"), mm_cfg).unwrap();

        // The Wine prefix is reused, don't pick up the log of a previous run.
        let _ = fs::remove_file(&log_file);

        environment.log_file = log_file;
        environment
    }

    pub fn read_log(&self) -> String {
        let log = fs::read_to_string(self.log_file.clone()).unwrap();
        if self.wine_prefix.is_some() {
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
        let mut command = if self.wine_prefix.is_some() {
            let mut command = Command::new("wine");
            command.arg(&self.player).arg(windows_path(swf));
            command
        } else {
            let mut command = Command::new(&self.player);
            command.arg(swf);
            command
        };
        self.configure(&mut command);
        command
    }

    fn configure(&self, command: &mut Command) {
        command.env("HOME", self.root.path().to_str().unwrap());
        command.env("LC_ALL", "C");
        if let Some(display) = &self.display {
            command.env("DISPLAY", &display.name);
        }
        // Some VDPAU drivers (e.g. NVIDIA's) kill Flash Player's X connection
        // on displays without DRI3, such as Xvfb. Flash Player works fine
        // without VDPAU, so don't load any driver.
        command.env("VDPAU_DRIVER", "none");
        if let Some(prefix) = &self.wine_prefix {
            command.env("WINEPREFIX", prefix);
            command.env("WINEDEBUG", "-all");
            // Don't ask to install Mono and Gecko when creating the prefix,
            // and don't create menu entries and file associations.
            command.env("WINEDLLOVERRIDES", "mscoree,mshtml=;winemenubuilder.exe=d");
        }
    }

    /// Creates the Wine prefix unless it already exists.
    ///
    /// Creating a prefix takes a while, so it has to finish before the player
    /// starts. Otherwise, the test would time out.
    fn init_wine_prefix(&self) -> anyhow::Result<()> {
        let prefix = self.wine_prefix.as_ref().unwrap();
        // Written once the prefix is fully created, as Wine's own files may
        // exist after an interrupted attempt.
        let marker = prefix.join(".ruffle.initialized");
        if marker.is_file() {
            return Ok(());
        }
        eprintln!("Creating the Wine prefix at {}", prefix.display());

        let mut command = Command::new("wine");
        command.args(["wineboot", "--init"]);
        self.run_wine_tool(command)
            .context("Failed to create the Wine prefix, is Wine installed?")?;

        // wineboot may return before the prefix is fully set up.
        let mut command = Command::new("wineserver");
        command.arg("--wait");
        self.run_wine_tool(command)
            .context("Failed to wait for the Wine prefix")?;

        fs::write(marker, "")?;
        Ok(())
    }

    /// Runs a Wine tool to completion, showing its errors.
    fn run_wine_tool(&self, mut command: Command) -> anyhow::Result<()> {
        self.configure(&mut command);
        let status = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .with_context(|| format!("Failed to run {}", command.get_program().display()))?;
        if !status.success() {
            return Err(anyhow!(
                "{} failed ({status})",
                command.get_program().display()
            ));
        }
        Ok(())
    }

    /// Returns the Unix path of the Windows user profile inside the Wine
    /// prefix, where Flash Player looks for `mm.cfg`.
    ///
    /// Wine names the profile after the Unix user, which isn't reliably
    /// known from the environment, so look for the only profile of a user.
    fn wine_user_profile(&self) -> anyhow::Result<PathBuf> {
        let users = self.wine_prefix.as_ref().unwrap().join("drive_c/users");
        let mut profiles = Vec::new();
        for entry in fs::read_dir(&users)? {
            let entry = entry?;
            let name = entry.file_name();
            if entry.file_type()?.is_dir() && name != "Default" && name != "Public" {
                profiles.push(entry.path());
            }
        }
        if profiles.len() != 1 {
            return Err(anyhow!(
                "Expected one Wine user profile in {}, found {}",
                users.display(),
                profiles.len()
            ));
        }
        Ok(profiles.pop().unwrap())
    }
}

impl Drop for PlayerEnvironment {
    fn drop(&mut self) {
        // Stop the processes Wine keeps running after the player exits, as
        // the next run might use them otherwise, e.g. after the lock is
        // released.
        if self.wine_prefix.is_some() {
            let mut command = Command::new("wineserver");
            command.arg("--kill");
            // Fails if the server has already stopped.
            let _ = self.run_wine_tool(command);
        }
    }
}

/// Locks the Wine prefix until the returned file is dropped.
///
/// Runs in the same prefix share `mm.cfg` and the log file, as Wine doesn't
/// let us change the user profile, so they can't run concurrently.
///
/// TODO: Support concurrent runs without waiting, e.g. using a separate
///       prefix for each run.
fn lock_wine_prefix(prefix: &Path) -> anyhow::Result<fs::File> {
    fs::create_dir_all(prefix)?;
    let file = fs::File::create(prefix.join(".ruffle.lock"))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            eprintln!(
                "Waiting for another run to stop using the Wine prefix at {}",
                prefix.display()
            );
            file.lock()?;
        }
        Err(fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    Ok(file)
}

/// Converts a Unix path to a Windows path, using Wine's default mapping of `/`
/// to drive `Z:`. Relative paths stay relative.
fn windows_path(path: &Path) -> String {
    let windows_path = path.display().to_string().replace('/', "\\");
    if path.is_absolute() {
        format!("Z:{windows_path}")
    } else {
        windows_path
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
