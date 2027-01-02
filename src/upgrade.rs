//! `trs upgrade` — detect how trs was installed and re-run the install
//! path to pick up the latest release. `upgrade_finish.rs` checks the result
//! and refreshes the agents' configs.
//!
//! Two install channels supported today: the `curl|sh` script and npm.
//! Source builds and Homebrew installs are detected but surfaced as
//! unsupported with an explicit manual command — better than silently
//! doing nothing or running the wrong thing.
//!
//! Detection is path-based against `std::env::current_exe()`. That's
//! coarse but reliable: each install writes to a well-known location,
//! so the running binary's parent directory uniquely identifies the
//! channel that put it there.

use crate::path_display::display_path;
use crate::update_check::newer;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) use finish::{finish, CHILD_ENV};

#[path = "upgrade_finish.rs"]
mod finish;

/// The install command of the docs, for this system.
pub(crate) const INSTALL_COMMAND: &str = if cfg!(windows) {
    "irm https://usetrs.dev/install.ps1 | iex"
} else {
    "curl -fsSL https://usetrs.dev/install.sh | sh"
};

/// The files of each release. Not the site, which serves whatever is in `main`.
const RELEASE_FILES: &str = "https://raw.githubusercontent.com/dPeluChe/trs";

const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// npm package name.
const NPM_PACKAGE: &str = "@dpeluche/trs";

/// Documentation link shown to users who land on an unsupported path.
const DOCS_INSTALL_URL: &str = "https://github.com/dPeluChe/trs#install";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallMethod {
    /// Installed via the official `curl|sh` script — target dir is
    /// typically `$HOME/.local/bin` or `$HOME/.trs/bin`.
    Curl,
    /// Installed via `npm install -g @dpeluche/trs` — lives under
    /// some node prefix's `lib/node_modules/@dpeluche/trs/bin/`.
    Npm,
    /// Built with `cargo install --path .` — lives under `$HOME/.cargo/bin/`.
    /// trs is not on crates.io, so there is nothing to upgrade from.
    Cargo,
    /// Installed via Homebrew formula — lives under `/opt/homebrew/`
    /// or `/usr/local/Cellar/`. Not auto-upgradable yet (needs tap
    /// published first).
    Brew,
    /// Unknown path — the binary was moved, symlinked, or built
    /// locally. Print manual options.
    Unknown,
}

impl InstallMethod {
    fn label(&self) -> &'static str {
        match self {
            Self::Curl => "curl|sh installer",
            Self::Npm => "npm",
            Self::Cargo => "cargo install",
            Self::Brew => "Homebrew",
            Self::Unknown => "unknown source",
        }
    }
}

/// False when there was something to do and it was not done.
pub(crate) fn run_upgrade(check_only: bool, skip_confirm: bool, binary_only: bool) -> bool {
    let exe = std::env::current_exe().ok();
    let method = detect_install_method(exe.as_deref());
    let latest = crate::update_check::latest_release();

    println!();
    println!("trs upgrade");
    println!();
    if let Some(p) = &exe {
        println!("  current binary: {}", p.display());
    }
    println!("  current version: {CURRENT}");
    match &latest {
        Some(v) => println!("  latest release:  {v}"),
        None => println!("  latest release:  unknown (could not reach GitHub)"),
    }
    println!("  detected method: {}", method.label());
    println!();

    match (method, exe) {
        (InstallMethod::Curl | InstallMethod::Npm, Some(exe)) => {
            let Some(latest) = latest else {
                eprintln!("Without the latest release there is nothing to upgrade to.");
                eprintln!("Try again in a moment, or install by hand: {DOCS_INSTALL_URL}");
                return false;
            };
            if !newer(&latest, CURRENT) {
                println!("Already on the latest version, nothing to update.");
                println!("To refresh the agents' configs: trs init --all --global --force");
                return true;
            }
            let plan = plan(method, &exe, &latest);
            if cfg!(windows) {
                println!("Windows does not replace a program while it runs, so run this yourself:");
            } else {
                println!("Will run:");
            }
            println!("  {}", plan.command);
            if !binary_only {
                println!("Then refresh (via the new binary):");
                println!("  trs init --all --global --force");
                println!("  trs output-saver --refresh");
            }
            if check_only || cfg!(windows) {
                return true;
            }
            if !skip_confirm && !crate::prompt::confirm("Proceed?", "pass --yes") {
                println!("aborted.");
                return true;
            }
            return run_shell(&plan.command) && finish(&plan.new_trs, CURRENT, !binary_only);
        }
        (InstallMethod::Cargo, _) => {
            println!("This trs was built from source, so trs upgrade cannot update it.");
            println!();
            println!("Rebuild from your clone:");
            println!("  cargo install --path . --force");
            println!("Or switch to the release binary:");
            println!("  {INSTALL_COMMAND}");
        }
        (InstallMethod::Brew, _) => {
            println!("trs upgrade does not support Homebrew yet");
            println!("(tap not published, tracked on the roadmap).");
            println!();
            println!("For now, see: {}", DOCS_INSTALL_URL);
        }
        _ => {
            println!("Could not identify the install channel from the binary path.");
            println!("The binary may have been moved, symlinked, or built from source.");
            println!();
            println!("Manual options:");
            println!("  {INSTALL_COMMAND}");
            println!("  npm install -g {}@latest", NPM_PACKAGE);
            println!();
            println!("More: {}", DOCS_INSTALL_URL);
        }
    }
    true
}

/// What the upgrade runs, and where the new trs is afterwards.
struct Plan {
    command: String,
    new_trs: PathBuf,
}

/// The installer of the release itself, pinned to it, and into the folder of the
/// trs that runs: left to choose, it can put the new one in another.
fn plan(method: InstallMethod, exe: &Path, latest: &str) -> Plan {
    if method == InstallMethod::Npm {
        return Plan {
            command: format!("npm install -g {NPM_PACKAGE}@{latest}"),
            new_trs: exe.to_path_buf(),
        };
    }
    let script = format!("{RELEASE_FILES}/v{latest}/docs/install");
    if cfg!(windows) {
        return Plan {
            command: format!("irm {script}.ps1 | iex"),
            new_trs: exe.to_path_buf(),
        };
    }
    let dir = exe.parent().unwrap_or(Path::new("."));
    let quoted = dir.to_string_lossy().replace('\'', r"'\''");
    Plan {
        command: format!(
            "curl -fsSL {script}.sh | TRS_VERSION=v{latest} TRS_INSTALL_DIR='{quoted}' sh"
        ),
        new_trs: dir.join("trs"),
    }
}

pub(crate) fn detect_install_method(exe: Option<&Path>) -> InstallMethod {
    let Some(path) = exe.map(display_path) else {
        return InstallMethod::Unknown;
    };

    // npm layouts: `**/node_modules/@dpeluche/trs/**` is unambiguous —
    // no other channel nests a node_modules segment.
    if path.contains("/node_modules/@dpeluche/trs/") || path.contains("/node_modules/.bin/trs") {
        return InstallMethod::Npm;
    }

    // Homebrew on both Apple Silicon (/opt/homebrew) and Intel
    // (/usr/local/Cellar). A stray `trs` binary in /usr/local/bin
    // that's a brew symlink would also match.
    if path.starts_with("/opt/homebrew/") || path.starts_with("/usr/local/Cellar/") {
        return InstallMethod::Brew;
    }

    let home = crate::tracker::home_dir();
    let inside = |dir: &Path| path.starts_with(&format!("{}/", display_path(dir)));
    if cargo_bin(home.as_deref()).is_some_and(|dir| inside(&dir)) {
        return InstallMethod::Cargo;
    }

    // curl|sh installer: writes to $HOME/.local/bin by default,
    // falls back to $HOME/.trs/bin or $HOME/bin. install.ps1 uses the same.
    let bins = [".local/bin", ".trs/bin", "bin"];
    if home.is_some_and(|home| bins.iter().any(|bin| inside(&home.join(bin)))) {
        return InstallMethod::Curl;
    }

    InstallMethod::Unknown
}

/// Cargo's default bin dir. CARGO_HOME respected if set.
fn cargo_bin(home: Option<&Path>) -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|home| home.join(".cargo")))
        .map(|dir| dir.join("bin"))
}

/// Run a shell command and return whether it succeeded. Stdout/stderr
/// inherit the terminal so the installer's progress shows live; under
/// `--json` they land in the document instead.
fn run_shell(cmd: &str) -> bool {
    println!();
    match Command::new("sh").arg("-c").arg(cmd).status() {
        Ok(s) if s.success() => true,
        Ok(s) => {
            let code = crate::process::exit_code_of(&s);
            eprintln!("\nupgrade command exited with code {code}");
            false
        }
        Err(e) => {
            eprintln!("\nfailed to spawn upgrade command: {e}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_installer_is_the_one_of_the_release_and_keeps_the_folder() {
        let p = plan(
            InstallMethod::Curl,
            Path::new("/home/o'hara/bin/trs"),
            "9.9.9",
        );
        assert_eq!(
            p.command,
            "curl -fsSL https://raw.githubusercontent.com/dPeluChe/trs/v9.9.9/docs/install.sh \
             | TRS_VERSION=v9.9.9 TRS_INSTALL_DIR='/home/o'\\''hara/bin' sh"
        );
        assert_eq!(p.new_trs, Path::new("/home/o'hara/bin/trs"));
    }

    #[test]
    fn npm_installs_the_version_that_was_shown() {
        let exe = Path::new("/n/node_modules/@dpeluche/trs/node_modules/@dpeluche/trs-cli/trs");
        let p = plan(InstallMethod::Npm, exe, "9.9.9");
        assert_eq!(p.command, "npm install -g @dpeluche/trs@9.9.9");
        assert_eq!(p.new_trs, exe);
    }

    #[test]
    fn detects_npm_install() {
        let p = PathBuf::from(
            "/Users/peluche/.nvm/versions/node/v20/lib/node_modules/@dpeluche/trs/bin/trs",
        );
        assert_eq!(detect_install_method(Some(&p)), InstallMethod::Npm);
    }

    #[test]
    fn detects_the_install_script_in_each_folder_it_writes_to() {
        let home = crate::tracker::home_dir().expect("a home folder");
        for dir in [home.join(".local"), home.join(".trs"), home.clone()] {
            let exe = dir.join("bin").join("trs");
            assert_eq!(detect_install_method(Some(&exe)), InstallMethod::Curl);
        }
        let other = home.join("bin-old").join("trs");
        assert_eq!(detect_install_method(Some(&other)), InstallMethod::Unknown);
    }

    #[test]
    fn detects_brew_install() {
        let p = PathBuf::from("/opt/homebrew/bin/trs");
        assert_eq!(detect_install_method(Some(&p)), InstallMethod::Brew);
    }

    #[test]
    fn detects_cargo_install() {
        let bin = cargo_bin(crate::tracker::home_dir().as_deref()).expect("a cargo folder");
        let exe = bin.join("trs");
        assert_eq!(detect_install_method(Some(&exe)), InstallMethod::Cargo);
    }

    #[test]
    fn unknown_for_built_from_source() {
        let p = PathBuf::from("/Users/dev/projects/trs/target/release/trs");
        assert_eq!(detect_install_method(Some(&p)), InstallMethod::Unknown);
    }

    #[test]
    fn unknown_for_none() {
        assert_eq!(detect_install_method(None), InstallMethod::Unknown);
    }
}
