//! Linux runtime: XylarBlox's private MacOBlox (Darling) engine.
pub mod dependencies;
mod inventory;
pub mod legacy;
pub mod macoblox;
pub mod macoblox_client;
pub mod managed;
#[cfg(all(test, target_os = "linux"))]
mod managed_tests;
pub mod process;
pub mod releases;
pub use macoblox::MacOBlox;
use std::{path::PathBuf, process::Command};

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
    pub tracked: bool,
}
impl LaunchPlan {
    pub fn command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        for (k, v) in &self.env {
            c.env(k, v);
        }
        if let Some(dir) = &self.cwd {
            c.current_dir(dir);
        }
        c
    }
}
pub fn valid_profile(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_path_traversal_profiles() {
        for s in ["../main", "main;echo", "", "a/b", ".main"] {
            assert!(!valid_profile(s));
        }
        assert!(valid_profile("Xylar-main_2"));
    }
}
