//! Forward-slash path output for consistent, agent-facing results.
//!
//! `Path::display()` / `to_string_lossy()` yield native separators, so on
//! Windows trs's real-filesystem commands (`search`, `find`) printed `\`
//! paths while everything else (and every other platform) used `/`. Agents
//! and downstream tooling want one stable shape, so trs normalizes textual
//! path output to `/` everywhere (issue #60). No-op on Unix.
//!
//! This is presentation only — it never touches the paths trs actually opens
//! or walks (Windows accepts `/` too, but we don't feed these strings back
//! into the filesystem APIs).

use std::path::Path;

/// Render `path` as a forward-slash string for output.
pub(crate) fn display_path(path: &Path) -> String {
    normalize(&path.to_string_lossy())
}

/// Shorten a displayed path by collapsing the `$HOME` prefix to `~`, then
/// normalizing separators. Presentation only — for user-facing CLI output
/// (install/upgrade/doctor) where repeated `/Users/<name>/…` prefixes are
/// pure noise. No-op when the path isn't under HOME.
pub(crate) fn tilde(s: &str) -> String {
    let s = normalize(s);
    let home = crate::tracker::home_dir().map(|h| display_path(&h));
    match home {
        Some(h) if s.starts_with(&h) => {
            format!("~{}", &s[h.len()..])
        }
        _ => s,
    }
}

/// `text` with the home folder as `~` wherever it appears, for what is shared.
pub(crate) fn hide_home(text: &str) -> String {
    let Some(home) = crate::tracker::home_dir() else {
        return text.to_string();
    };
    // Windows writes the same folder with either separator.
    text.replace(home.to_string_lossy().as_ref(), "~")
        .replace(&display_path(&home), "~")
}

/// The working directory plus a trailing separator, in the native form a
/// tool prints it, for cutting absolute paths down to project-relative ones.
/// Empty when the cwd is unknown.
pub(crate) fn cwd_prefix() -> String {
    std::env::current_dir()
        .map(|d| dir_prefix(&d))
        .unwrap_or_default()
}

/// `dir` plus a trailing separator; empty for an empty path, so a replace
/// with it never strips every `/`.
pub(crate) fn dir_prefix(dir: &Path) -> String {
    let s = dir.to_string_lossy();
    if s.is_empty() {
        return String::new();
    }
    format!("{s}{}", std::path::MAIN_SEPARATOR)
}

/// Normalize an already-stringified path's separators to `/`.
pub(crate) fn normalize(s: &str) -> String {
    #[cfg(windows)]
    {
        s.replace('\\', "/")
    }
    #[cfg(not(windows))]
    {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn normalizes_on_windows_only() {
        // On Unix, backslash is a valid filename char and must be preserved;
        // on Windows it's the separator and becomes `/`.
        let out = normalize(r"src\router\handlers");
        #[cfg(windows)]
        assert_eq!(out, "src/router/handlers");
        #[cfg(not(windows))]
        assert_eq!(out, r"src\router\handlers");
        // Forward slashes are untouched on every platform.
        assert_eq!(normalize("src/router/handlers"), "src/router/handlers");
    }

    #[test]
    fn tilde_collapses_home_prefix() {
        use super::tilde;
        if let Some(home) = crate::tracker::home_dir() {
            let file = home.join(".gemini").join("settings.json");
            assert_eq!(tilde(&file.to_string_lossy()), "~/.gemini/settings.json");
        }
        // A path outside HOME is returned unchanged (separator-normalized).
        assert_eq!(tilde("/etc/hosts"), "/etc/hosts");
    }
}
