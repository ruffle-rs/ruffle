use crate::flashplayer::config::FlashPlayerDefinition;
use ruffle_test_framework::test::Test;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

#[derive(Debug)]
pub struct PlayerEnvironment;

impl PlayerEnvironment {
    pub fn new(_test: &Test, _player: &FlashPlayerDefinition) -> Self {
        panic!("Unsupported platform :( Feel free to add support and open a PR!");
    }

    pub fn read_log(&self) -> String {
        panic!("Unsupported platform :( Feel free to add support and open a PR!");
    }

    pub fn log_file_last_modified(&self) -> Option<SystemTime> {
        None
    }

    pub fn command(&self, _swf: &Path) -> Command {
        panic!("Unsupported platform :( Feel free to add support and open a PR!");
    }
}
