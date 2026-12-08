//! Codex CLI paths. The `trs rewrite` PreToolUse hook needs codex-cli 0.134
//! or newer, the first release that applies `updatedInput.command`.

/// `$CODEX_HOME`, else `<home>/.codex`: Codex reads config, hooks and AGENTS.md there.
pub(crate) fn dir(home: &std::path::Path) -> std::path::PathBuf {
    crate::agent_home::path(home, ".codex")
}
