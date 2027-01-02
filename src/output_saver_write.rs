//! The write half of `output-saver`: installing a block into an agent
//! config and removing it again. Kept apart from the read half (verify and
//! scan) in `output_saver_core.rs`: the seam is mutating versus read-only,
//! not disk versus no disk. Scanning reads files too.

use std::fs;

use crate::fs_atomic::read_config;
use crate::output_saver::{
    sentinel_wrapped, standalone_file, IMPORT_FILENAME, IMPORT_FILENAME_LEGACY, SENTINEL_END,
    SENTINEL_START,
};
use crate::output_saver_core::{replace_between, resolve_target_with_home, Target};

pub(crate) fn install_agent(agent_id: &str) -> Result<String, String> {
    let home = crate::tracker::home_dir();
    install_agent_with_home(agent_id, home.as_deref())
}

pub(crate) fn install_agent_with_home(
    agent_id: &str,
    home: Option<&std::path::Path>,
) -> Result<String, String> {
    let target = resolve_target_with_home(agent_id, home);
    match target {
        Target::NotSupported { reason } => Err(reason.to_string()),
        Target::Imported { dir, root_file } => {
            let root_path = dir.join(&root_file);
            let existing = read_config(&root_path)?;
            fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;

            let saver_path = dir.join(IMPORT_FILENAME);
            fs::write(&saver_path, standalone_file())
                .map_err(|e| format!("{}: {}", saver_path.display(), e))?;

            let import_line = format!("@{}", IMPORT_FILENAME);
            let mut updated =
                crate::text_util::without_line(&existing, &format!("@{IMPORT_FILENAME_LEGACY}"));
            if !updated.contains(&import_line) {
                if !updated.is_empty() && !updated.ends_with('\n') {
                    updated.push('\n');
                }
                updated.push_str(&format!("{import_line}\n"));
            }
            write_changes(&root_path, &existing, &updated)?;
            let _ = fs::remove_file(dir.join(IMPORT_FILENAME_LEGACY));
            // The `@import` line into the root config is an implementation
            // detail — showing just the trs.md path keeps refresh output
            // scannable (this same message repeats for every import-based
            // agent, several of which share ~/.gemini/trs.md).
            Ok(format!(
                "wrote {}",
                crate::path_display::tilde(&saver_path.display().to_string())
            ))
        }
        Target::RulesDir { path, header } => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
            }
            fs::write(&path, crate::output_saver_core::rules_dir_content(header))
                .map_err(|e| format!("{}: {}", path.display(), e))?;
            Ok(format!(
                "wrote {}",
                crate::path_display::tilde(&path.display().to_string())
            ))
        }
        Target::Plugin { dir, legacy_rule } => {
            for (path, content) in crate::output_saver_core::plugin_files(&dir) {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("{}: {}", parent.display(), e))?;
                }
                fs::write(&path, content).map_err(|e| format!("{}: {}", path.display(), e))?;
            }
            // Cursor never read the old location; leaving it would give a
            // second copy the day it does.
            let migrated = legacy_rule
                .filter(|p| crate::output_saver_core::is_trs_file(p))
                .is_some_and(|p| fs::remove_file(p).is_ok());
            Ok(format!(
                "wrote {} (the Grok Build app loads it after Developer: Reload Window){}",
                crate::path_display::tilde(&dir.display().to_string()),
                if migrated {
                    "; removed the old ~/.cursor/rules file, which the app does not read"
                } else {
                    ""
                }
            ))
        }
        Target::InlineFile { path } => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
            }
            let existing = read_config(&path)?;
            let updated = if existing.contains(SENTINEL_START) && existing.contains(SENTINEL_END) {
                replace_between(&existing, SENTINEL_START, SENTINEL_END, &sentinel_wrapped())
            } else if existing.is_empty() {
                sentinel_wrapped().trim_start().to_string()
            } else {
                format!("{}{}", existing.trim_end(), sentinel_wrapped())
            };
            crate::fs_atomic::write_if_unchanged(&path, &existing, &updated)
                .map_err(|e| format!("{}: {}", path.display(), e))?;
            Ok(format!(
                "updated {}",
                crate::path_display::tilde(&path.display().to_string())
            ))
        }
    }
}

/// `updated` in the user's file, if it says anything else than `existing`.
fn write_changes(path: &std::path::Path, existing: &str, updated: &str) -> Result<(), String> {
    if updated == existing {
        return Ok(());
    }
    crate::fs_atomic::write_if_unchanged(path, existing, updated)
        .map_err(|e| format!("{}: {}", path.display(), e))
}

/// Remove our install for `agent_id`. Deletes the standalone file +
/// import line (for Imported / RulesDir) or the sentinel block (for
/// InlineFile). No-op when nothing was installed.
pub(crate) fn remove_agent(agent_id: &str) -> Result<String, String> {
    let home = crate::tracker::home_dir();
    remove_agent_with_home(agent_id, home.as_deref())
}

pub(crate) fn remove_agent_with_home(
    agent_id: &str,
    home: Option<&std::path::Path>,
) -> Result<String, String> {
    let target = resolve_target_with_home(agent_id, home);
    match target {
        Target::NotSupported { reason } => Err(reason.to_string()),
        Target::Imported { dir, root_file } => {
            let root_path = dir.join(&root_file);
            let existing = read_config(&root_path)?;
            let saver_path = dir.join(IMPORT_FILENAME);
            for old in [&saver_path, &dir.join(IMPORT_FILENAME_LEGACY)] {
                if old.exists() {
                    fs::remove_file(old).map_err(|e| format!("{}: {}", old.display(), e))?;
                }
            }
            let mut stripped = existing.clone();
            for name in [IMPORT_FILENAME, IMPORT_FILENAME_LEGACY] {
                stripped = crate::text_util::without_line(&stripped, &format!("@{name}"));
            }
            write_changes(&root_path, &existing, &stripped)?;
            Ok(format!("removed {} and import line", saver_path.display()))
        }
        Target::RulesDir { path, .. } => {
            if path.exists() {
                fs::remove_file(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
                Ok(format!("removed {}", path.display()))
            } else {
                Ok(format!("nothing to remove at {}", path.display()))
            }
        }
        Target::Plugin { dir, legacy_rule } => {
            let mut removed = false;
            for (path, _) in crate::output_saver_core::plugin_files(&dir) {
                if path.exists() {
                    fs::remove_file(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
                    removed = true;
                }
            }
            if let Some(old) = legacy_rule.filter(|p| crate::output_saver_core::is_trs_file(p)) {
                removed |= fs::remove_file(old).is_ok();
            }
            // Only empty folders go: anything a user added next to ours stays.
            for sub in ["rules", ".cursor-plugin", ""] {
                let _ = fs::remove_dir(dir.join(sub));
            }
            if removed {
                Ok(format!("removed {}", dir.display()))
            } else {
                Ok(format!("nothing to remove at {}", dir.display()))
            }
        }
        Target::InlineFile { path } => {
            let existing = read_config(&path)?;
            if existing.contains(SENTINEL_START) && existing.contains(SENTINEL_END) {
                let stripped = replace_between(&existing, SENTINEL_START, SENTINEL_END, "");
                crate::fs_atomic::write_if_unchanged(
                    &path,
                    &existing,
                    &(stripped.trim_end_matches('\n').to_string() + "\n"),
                )
                .map_err(|e| format!("{}: {}", path.display(), e))?;
                Ok(format!(
                    "removed output-saver block from {}",
                    path.display()
                ))
            } else {
                Ok(format!("no output-saver block in {}", path.display()))
            }
        }
    }
}
