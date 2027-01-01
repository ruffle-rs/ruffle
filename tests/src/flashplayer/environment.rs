//! The environment Flash Player runs in, one for each run.
//!
//! Environments are safe to use concurrently, from multiple threads or
//! processes: runs don't interfere with each other, though a run may have to
//! wait for another one to finish.
//!
//! Implementations must uphold this, e.g. by isolating the files a run uses,
//! or by locking them for the duration of the run.

cfg_select! {
    target_os = "linux" => {
        mod fontconfig;
        mod linux;
        mod wine;
        pub use linux::*;
    }
    _ => {
        mod unsupported;
        pub use unsupported::*;
    }
}
