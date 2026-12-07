//! Where each agent keeps its user config. Most agents move it with an env
//! var, and trs wrote hooks and rules to the default dir regardless, where the
//! agent never read them. Sources per row: docs/development/agent-integrations.md.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
enum Moves {
    /// The var replaces the dir that matched the row.
    Dir,
    /// The var replaces `$HOME`; the dir keeps its name under it.
    Home,
    /// The var replaces `~/.config` (XDG).
    XdgConfig,
}

/// First matching row wins, so a pinned subdir must come before its parent.
/// A row with no vars pins the path to `$HOME`.
const ROOTS: &[(&str, &[(&str, Moves)])] = &[
    (".claude", &[("CLAUDE_CONFIG_DIR", Moves::Dir)]),
    (".codex", &[("CODEX_HOME", Moves::Dir)]),
    // Antigravity reads ~/.gemini even when Gemini CLI moved.
    (".gemini/antigravity", &[]),
    (".gemini/antigravity-ide", &[]),
    (".gemini/antigravity-cli", &[]),
    (".gemini", &[("GEMINI_CLI_HOME", Moves::Home)]),
    // VS Code reads ~/.copilot/hooks whatever COPILOT_HOME says.
    (".copilot/hooks", &[]),
    (".copilot", &[("COPILOT_HOME", Moves::Dir)]),
    (".grok", &[("GROK_HOME", Moves::Dir)]),
    (".factory", &[("FACTORY_HOME_OVERRIDE", Moves::Home)]),
    (
        ".config/opencode",
        &[
            ("OPENCODE_CONFIG_DIR", Moves::Dir),
            ("XDG_CONFIG_HOME", Moves::XdgConfig),
        ],
    ),
    (
        ".config/kilo",
        &[
            ("KILO_CONFIG_DIR", Moves::Dir),
            ("XDG_CONFIG_HOME", Moves::XdgConfig),
        ],
    ),
    (".pi/agent", &[("PI_CODING_AGENT_DIR", Moves::Dir)]),
    (".kiro", &[("KIRO_HOME", Moves::Dir)]),
];

/// `home.join(rel)`, unless the agent that owns `rel` was moved by its env var.
pub(crate) fn path(home: &Path, rel: &str) -> PathBuf {
    // Unit tests pass their own HOME and must not follow the developer's vars.
    resolve(home, rel, |k| {
        if cfg!(test) {
            None
        } else {
            std::env::var_os(k)
        }
    })
}

fn resolve(home: &Path, rel: &str, var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    let rel_path = Path::new(rel);
    let Some((prefix, vars)) = ROOTS
        .iter()
        .find(|(prefix, _)| rel_path.starts_with(prefix))
    else {
        return home.join(rel);
    };
    for (name, moves) in *vars {
        let Some(value) = var(name).filter(|v| !v.is_empty()).map(PathBuf::from) else {
            continue;
        };
        // A relative value, or one at or above $HOME, would scatter files; agents ignore those too.
        if !value.is_absolute() || (matches!(moves, Moves::Dir) && home.starts_with(&value)) {
            continue;
        }
        let rest = match moves {
            Moves::Dir => rel_path.strip_prefix(prefix),
            Moves::Home => Ok(rel_path),
            Moves::XdgConfig => rel_path.strip_prefix(".config"),
        };
        let rest = rest.unwrap_or(rel_path);
        return if rest.as_os_str().is_empty() {
            value
        } else {
            value.join(rest)
        };
    }
    home.join(rel)
}

#[cfg(test)]
#[path = "agent_home_tests.rs"]
mod tests;
