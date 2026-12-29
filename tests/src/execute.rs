use crate::flashplayer::FlashPlayer;
use crate::flashplayer::config::FlashHarnessConfig;
use crate::flashplayer::environment::PlayerEnvironment;
use crate::{TestFilterOptions, find_root_dir, load_test_dir};
use clap::Args;
use ruffle_core::DEFAULT_PLAYER_VERSION;
use ruffle_fs_tests_runner::FsTestsRunner;
use ruffle_test_framework::environment::CompileMode;
use std::time::Duration;

#[derive(Args)]
pub struct ExecuteOptions {
    #[command(flatten)]
    filter: TestFilterOptions,

    /// Forcefully quit the test after the given amount of seconds has elapsed.
    #[arg(long, default_value_t = 3.0)]
    max_duration: f32,

    /// Forcefully quit the test after the given amount of seconds of inactivity (no log output),
    /// counted from the player's first log output.
    #[arg(long, default_value_t = 0.5)]
    max_idle: f32,

    /// Save the output to the test's "expected output" file.
    #[arg(short, long)]
    save_output: bool,

    /// Whether tests should be compiled before running.
    #[arg(short, long)]
    compile: bool,

    /// Skip tests which require a Flash Player version we don't have.
    #[arg(long)]
    skip_no_player: bool,
}

pub fn main_execute(options: ExecuteOptions) {
    if options.filter.is_empty() {
        panic!(
            "Running `execute` on every single test is inadvisable. Please specify any kind of filter."
        );
    }

    let config = FlashHarnessConfig::load().unwrap();
    let mut runner = FsTestsRunner::new();
    options.filter.apply(&mut runner);
    runner
        .with_root_dir(find_root_dir())
        .with_canonicalize_paths(true)
        .with_test_loader(Box::new(move |params, register_trial| {
            for test in load_test_dir(&params.test_dir, params.test_name) {
                register_trial((params.test_dir_real.clone().into_owned(), test));
            }
        }))
        .with_sorter(Box::new(|a, b| a.1.name().cmp(b.1.name())));
    let tests = runner.find_tests();
    for (test_dir, test) in tests {
        let swf_path_real = test_dir.join(test.swf_path.as_str().trim_start_matches(['/']));
        let version = test
            .options
            .player_options
            .version()
            .unwrap_or(DEFAULT_PLAYER_VERSION.major);

        let platform = test.options.player_options.platform();
        let Some(definition) = config.get_player(version, platform) else {
            let player = match platform {
                Some(platform) => format!("{version} for {platform:?}"),
                None => version.to_string(),
            };
            if options.skip_no_player {
                eprintln!(
                    "Skipping '{}' because it requires player {player}, which was not found",
                    test.name
                );
                continue;
            } else {
                panic!(
                    "Could not find a Flash Player debug executable for version {player} in .flash_players.toml"
                )
            }
        };

        test.compile(match options.compile {
            true => CompileMode::CompileSilently,
            false => CompileMode::UsePrecompiled,
        })
        .unwrap();
        let environment = PlayerEnvironment::new(test.options.log_warnings, definition);
        let output = FlashPlayer::run(
            &environment,
            &swf_path_real,
            Duration::from_secs_f32(options.max_duration),
            Duration::from_secs_f32(options.max_idle),
        );
        if options.save_output {
            let output_path = test_dir.join(test.output_path.as_str().trim_start_matches(['/']));
            std::fs::write(output_path, &output).unwrap();
        }
        println!("Test output:\n{output}");
    }
}
