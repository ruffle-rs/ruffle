use anyhow::{Context, anyhow};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Flash Player's settings with only an empty `trustedPaths` object.
///
/// Without it, Flash Player 32 logs dozens of unrelated warnings when run using
/// Wine, e.g. "valueOf is not a function".
const PLAYER_SETTINGS: &[u8] = b"\
    \x00\xbf\x00\x00\x00\x2bTCSO\x00\x04\x00\x00\x00\x00\
    \x00\x08settings\x00\x00\x00\x00\
    \x00\x0ctrustedPaths\x03\x00\x00\x09\x00";

/// A Wine prefix, locked until it's dropped.
///
/// Runs in the same prefix share `mm.cfg` and the log file, as Wine doesn't
/// let us change the user profile, so they can't run concurrently.
///
/// TODO: Support concurrent runs without waiting, e.g. using a separate
///       prefix for each run.
#[derive(Debug)]
pub struct WinePrefix {
    path: PathBuf,
    env: HashMap<&'static str, OsString>,
    _lock: fs::File,
}

impl WinePrefix {
    /// Locks the prefix, and creates it unless it already exists.
    ///
    /// Everything in the prefix runs with the given environment variables, and
    /// the ones needed by Wine.
    pub fn open(path: &Path, env: &HashMap<&'static str, OsString>) -> anyhow::Result<Self> {
        let mut env = env.clone();
        // Wine needs a UTF-8 locale to open files with non-ASCII paths.
        env.insert("LC_ALL", "C.UTF-8".into());
        env.insert("WINEPREFIX", path.into());
        env.insert("WINEDEBUG", "-all".into());
        // Don't ask to install Mono and Gecko when creating the prefix,
        // and don't create menu entries and file associations.
        env.insert(
            "WINEDLLOVERRIDES",
            "mscoree,mshtml=;winemenubuilder.exe=d".into(),
        );

        let prefix = Self {
            path: path.to_owned(),
            env,
            _lock: lock(path)?,
        };
        // A killed run releases the lock, but leaves its player running.
        prefix.stop();
        prefix.init()?;
        Ok(prefix)
    }

    /// Creates a command running the Windows player with the given SWF.
    pub fn command(&self, player: &Path, swf: &Path) -> Command {
        let mut command = Command::new("wine");
        command.arg(player).arg(windows_path(swf)).envs(&self.env);
        command
    }

    /// Creates the prefix unless it already exists.
    ///
    /// Creating a prefix takes a while, so it has to finish before the player
    /// starts. Otherwise, the test would time out.
    fn init(&self) -> anyhow::Result<()> {
        // Written once the prefix is fully created, as Wine's own files may
        // exist after an interrupted attempt.
        let marker = self.path.join(".ruffle.initialized");
        if marker.is_file() {
            return Ok(());
        }
        eprintln!("Creating the Wine prefix at {}", self.path.display());

        self.run_tool("wine", &["wineboot", "--init"])
            .context("Failed to create the Wine prefix, is Wine installed?")?;

        // wineboot may return before the prefix is fully set up.
        self.run_tool("wineserver", &["--wait"])
            .context("Failed to wait for the Wine prefix")?;

        fs::write(marker, "")?;
        Ok(())
    }

    /// Stops all processes running in the prefix.
    fn stop(&self) {
        // Fails if no server is running.
        let _ = self.run_tool("wineserver", &["--kill"]);
    }

    /// Runs a Wine tool to completion, showing its errors.
    fn run_tool(&self, tool: &str, args: &[&str]) -> anyhow::Result<()> {
        let status = Command::new(tool)
            .args(args)
            .envs(&self.env)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .with_context(|| format!("Failed to run {tool}"))?;
        if !status.success() {
            return Err(anyhow!("{tool} failed ({status})"));
        }
        Ok(())
    }

    /// Returns the Unix path of the Windows user profile, where Flash Player
    /// looks for `mm.cfg`.
    ///
    /// Wine names the profile after the Unix user, which isn't reliably
    /// known from the environment, so look for the only profile of a user.
    pub fn user_profile(&self) -> anyhow::Result<PathBuf> {
        let users = self.path.join("drive_c/users");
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

    /// Removes everything Flash Player saved in the user profile, as the prefix
    /// is reused, e.g. the log and shared objects of a previous run.
    ///
    /// Returns the directory where Flash Player keeps its data.
    pub fn reset_player_data(&self) -> anyhow::Result<PathBuf> {
        let macromedia = self.user_profile()?.join("AppData/Roaming/Macromedia");
        if macromedia.exists() {
            fs::remove_dir_all(&macromedia)
                .with_context(|| format!("Failed to remove {}", macromedia.display()))?;
        }

        let player_data = macromedia.join("Flash Player");
        let settings = player_data.join("macromedia.com/support/flashplayer/sys");
        fs::create_dir_all(&settings)?;
        fs::write(settings.join("settings.sol"), PLAYER_SETTINGS)?;
        Ok(player_data)
    }
}

impl Drop for WinePrefix {
    fn drop(&mut self) {
        // Stop the processes Wine keeps running after the player exits, as
        // the next run might use them otherwise. The lock is released later.
        self.stop();
    }
}

/// Locks the Wine prefix until the returned file is dropped.
fn lock(prefix: &Path) -> anyhow::Result<fs::File> {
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
