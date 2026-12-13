//! [D] ours, #313: macOS has no `kdialog` or `zenity`; `osascript` is in every
//! install. Text goes in as `argv`, never spliced into the script. `tests` below
//! compiles each script on a Mac; no test presses a button.

use std::path::PathBuf;
use std::process::{Command, Output};

fn script(lines: &[&str], args: &[&str]) -> Command {
    let mut c = Command::new("osascript");
    c.args(["-e", "on run argv"]);
    for l in lines {
        c.args(["-e", l]);
    }
    c.args(["-e", "end run", "--"]).args(args);
    c
}

/// `activate`: osascript is a background process and its box opens behind Finder.
fn front<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    [&["activate"], lines].concat()
}

/// osascript(1): exit 0, or 1 with error -128 when the person cancels.
fn run(lines: &[&str], args: &[&str]) -> Option<Output> {
    script(&front(lines), args).output().ok()
}

const ERROR: &str = "display alert (item 1 of argv) message (item 2 of argv) as critical";
const ASK: &str = "display dialog (item 2 of argv) with title (item 1 of argv) buttons {\"Cancel\", \"OK\"} default button \"OK\" cancel button \"Cancel\"";
const FOLDER: &str = "return POSIX path of (choose folder with prompt (item 1 of argv))";
const FILES: [&str; 6] = [
    "set fs to choose file with prompt (item 1 of argv) default location (path to downloads folder) with multiple selections allowed",
    "set out to \"\"",
    "repeat with f in fs",
    "set out to out & POSIX path of f & linefeed",
    "end repeat",
    "return out",
];

/// Not waited on: a crash or fatal error exits at once and the box outlives it.
pub fn error(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    let _ = script(&front(&[ERROR]), &[title, text]).spawn();
}

/// Waited on, unlike `error`: `launch::pick` opens the chooser again behind it.
pub fn tell(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    let _ = run(&[ERROR], &[title, text]);
}

pub fn ask(title: &str, text: &str) -> bool {
    run(&[ASK], &[title, text]).is_some_and(|o| o.status.success())
}

pub fn pick_folder(title: &str) -> Option<PathBuf> {
    let out = run(&[FOLDER], &[title])?;
    let path = String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string();
    (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
}

pub fn pick_files(title: &str) -> super::Picked {
    let Some(out) = run(&FILES, &[title]) else {
        return super::Picked::NoPicker;
    };
    let files: Vec<PathBuf> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    if !out.status.success() || files.is_empty() {
        return super::Picked::Cancelled;
    }
    super::Picked::Files(files)
}

pub fn registry_path(_: &str, _: &str) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: the `"--"` in `script`.
    #[test]
    fn text_reaches_the_script_as_arguments_even_when_it_starts_with_a_dash() {
        let out = script(&["return (item 1 of argv) & \"|\" & (item 2 of argv)"], &["-a \"b\"", "c"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim_end(), "-a \"b\"|c");
    }

    /// osacompile(1) checks the grammar and shows nothing. Ablation: `cancel button` in `ASK`,
    /// misspelt.
    #[test]
    fn every_dialog_script_compiles() {
        let scripts: [&[&str]; 4] = [&[ERROR], &[ASK], &[FOLDER], &FILES];
        for (i, lines) in scripts.iter().enumerate() {
            let out = std::env::temp_dir().join(format!("l2-os-mac-{}-{i}.scpt", std::process::id()));
            let mut c = Command::new("osacompile");
            c.arg("-o").arg(&out).args(["-e", "on run argv", "-e", "activate"]);
            for l in *lines {
                c.args(["-e", l]);
            }
            let done = c.args(["-e", "end run"]).output().unwrap();
            let _ = std::fs::remove_file(&out);
            assert!(done.status.success(), "{lines:?}: {}", String::from_utf8_lossy(&done.stderr));
        }
    }
}
