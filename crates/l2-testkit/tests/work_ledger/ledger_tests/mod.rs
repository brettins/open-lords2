mod schema;
mod view;
mod branches;
mod brief;

use super::*;

use std::path::Path;
use std::process::{Command, Output};

fn scratch_git(dir: &Path, empty_config: &Path, args: &[&str]) -> Option<Output> {
    Command::new("git")
        .args(["-c", "user.name=l2 fixture", "-c", "user.email=fixture@invalid", "-c", "core.autocrlf=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", empty_config)
        .output()
        .ok()
        .filter(|o| o.status.success())
}
