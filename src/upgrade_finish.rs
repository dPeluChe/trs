//! After `trs upgrade` ran the installer: is the trs in that place newer, and then
//! its hooks and rules in the agents' configs. Everything goes through the path of
//! the new binary: `trs` in the PATH can be another install.

use std::path::Path;

use crate::classifier::build_command;
use crate::update_check::newer;

/// Set on every `trs` process upgrade spawns. Those children inherit stdout,
/// so anything they print lands inside upgrade's own output.
pub(crate) const CHILD_ENV: &str = "TRS_UPGRADE_CHILD";

/// Check `new_trs` and, with `refresh`, update the configs. Nothing is written
/// unless it runs, is newer than `old`, and the configs are valid JSON.
pub(crate) fn finish(new_trs: &Path, old: &str, refresh: bool) -> bool {
    println!();
    println!("Running post-install checks...");
    let Some(version) = version_of(new_trs) else {
        eprintln!("  ! {} did not respond to --version", new_trs.display());
        eprintln!("    Agent configs were not changed. Verify the install manually.");
        return false;
    };
    if !newer(&version, old) {
        let what = if newer(old, &version) {
            format!("is {version} now, older than {old}")
        } else {
            format!("is still {version}: the installer did not replace it")
        };
        eprintln!("  ! {} {what}", new_trs.display());
        eprintln!("    Agent configs were not changed.");
        return false;
    }
    println!("  ok  {old} -> {version}");
    if !refresh {
        return true;
    }
    if let Some(bad_path) = first_broken_hook_json() {
        eprintln!("  ! hook config {} is not valid JSON", bad_path.display());
        eprintln!("    fix that file manually, then run: trs init --all --global --force");
        eprintln!("    Agent configs were not changed.");
        return false;
    }
    println!("  ok  existing hook configs parse as valid JSON");

    // Both commands once, up front: echoed right before its output, each read as
    // the same line twice.
    println!();
    println!("Refreshing agent integrations with v{version} templates:");
    println!("  trs init --all --global --force");
    println!("  trs output-saver --refresh");
    println!();
    let hooks = run(new_trs, &["init", "--all", "--global", "--force"]);
    if !hooks {
        eprintln!("  warning: hook refresh failed, run manually if needed");
    }
    println!();
    let rules = run(new_trs, &["output-saver", "--refresh"]);
    if !rules {
        eprintln!("  warning: output-saver refresh failed, run manually if needed");
    }

    println!();
    println!("upgrade complete. Restart any open shells to pick up the new binary.");
    crate::report::print_hint();
    hooks && rules
}

fn run(trs: &Path, args: &[&str]) -> bool {
    build_command(trs, args)
        .env(CHILD_ENV, "1")
        .status()
        .is_ok_and(|s| s.success())
}

/// The second word of `trs 1.2.3`.
fn version_of(trs: &Path) -> Option<String> {
    let out = build_command(trs, &["--version"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let version = text.split_whitespace().nth(1)?.to_string();
    out.status.success().then_some(version)
}

/// Return the first hook-config JSON file in `$HOME` that fails to
/// parse. Used by `refresh_configs` to bail out before our JSON merge
/// layer tries to edit a corrupt file. Returns `None` when everything
/// is clean (or when no configs exist yet).
fn first_broken_hook_json() -> Option<std::path::PathBuf> {
    let home = crate::tracker::home_dir()?;
    let candidates = [
        ".claude/settings.json",
        ".claude/hooks.json",
        ".gemini/settings.json",
        ".cursor/hooks.json",
        ".factory/settings.json",
    ];
    for rel in candidates {
        let path = crate::agent_home::path(&home, rel);
        if !path.exists() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue; // unreadable isn't "corrupt", init's own error path will handle
        };
        if content.trim().is_empty() {
            continue;
        }
        if serde_json::from_str::<serde_json::Value>(&content).is_err() {
            return Some(path);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    /// A `trs` that says it is `version`, and the calls it got after `finish`.
    fn finish_with(version: &str, refresh: bool) -> (bool, String) {
        let dir = tempfile::tempdir().unwrap();
        let trs = dir.path().join("trs");
        let calls = dir.path().join("calls");
        let body = format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && echo \"trs {version}\" && exit\necho \"$@\" >> '{}'\n",
            calls.display()
        );
        std::fs::write(&trs, body).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&trs, std::fs::Permissions::from_mode(0o755)).unwrap();
        let done = finish(&trs, "0.10.9", refresh);
        (done, std::fs::read_to_string(calls).unwrap_or_default())
    }

    #[cfg(unix)]
    #[test]
    fn a_newer_trs_refreshes_the_configs_itself() {
        let (done, calls) = finish_with("0.10.10", true);
        assert!(done);
        assert_eq!(
            calls,
            "init --all --global --force\noutput-saver --refresh\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_same_or_an_older_trs_changes_no_config() {
        for version in ["0.10.9", "0.9.99", "", "garbage"] {
            assert_eq!(
                finish_with(version, true),
                (false, String::new()),
                "{version}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn binary_only_checks_the_version_and_stops() {
        assert_eq!(finish_with("0.11.0", false), (true, String::new()));
        assert!(!finish_with("0.10.9", false).0);
    }

    #[test]
    fn no_trs_in_its_place_is_a_failure() {
        assert!(!finish(Path::new("/nonexistent/trs"), "0.1.0", true));
    }
}
