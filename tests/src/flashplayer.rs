use crate::flashplayer::environment::PlayerEnvironment;
use std::path::Path;
use std::time::{Duration, Instant};

pub mod config;
pub mod environment;

pub struct FlashPlayer;

impl FlashPlayer {
    pub fn run(
        environment: &PlayerEnvironment,
        swf: &Path,
        max_duration: Duration,
        max_idle: Duration,
    ) -> String {
        let mut child = environment
            .command(swf)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let start = Instant::now();
        let mut last_activity = Instant::now();
        let mut last_log_time = None;
        while child.try_wait().unwrap().is_none() {
            std::thread::sleep(Duration::from_millis(100));
            let log_time = environment.log_file_last_modified();
            if log_time != last_log_time {
                last_log_time = log_time;
                last_activity = Instant::now();
            }
            // Only count idle time once the player has started logging, as
            // starting it may take a while (e.g. using Wine).
            let idle = last_log_time.is_some() && last_activity.elapsed() > max_idle;
            if start.elapsed() > max_duration || idle {
                child.kill().unwrap();
                child.wait().unwrap();
                break;
            }
        }
        environment.read_log()
    }
}
