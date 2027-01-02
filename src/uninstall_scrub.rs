//! File-level surgery for `trs uninstall`: the helpers that actually touch
//! disk, split out of `uninstall.rs` so that file stays about the flow
//! (which tool, which prompt, what to report) rather than about JSON
//! scrubbing and sentinel removal.

use std::fs;
use std::path::Path;

use crate::fs_atomic::read_config;
use crate::hook_json::drop_trs;
use crate::init::{file_has_any_trs_marker, AiTool};
use crate::init_install_rules::{is_own_rules_file, plain_rules_range};
use crate::output_saver::IMPORT_FILENAME;
use crate::output_saver_core::{scan_agent, Agent, Status, Target, AGENTS};

/// Filter `hooks.*[]` arrays in a JSON config to drop entries whose
/// `command` contains `trs rewrite`. Empty arrays are kept (they're
/// user-shaped — we don't reorganize). Returns `Some(msg)` if the file
/// changed, `None` if it was a no-op (file missing or already clean).
pub(crate) fn scrub_trs_from_json(path: &Path, dry_run: bool) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !crate::hook_json::is_hook_text(&content) {
        return Ok(None);
    }
    let mut val: serde_json::Value = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    let mut removed = 0;
    if let Some(hooks) = val.get_mut("hooks").and_then(|h| h.as_object_mut()) {
        for (_event, event_val) in hooks.iter_mut() {
            if let Some(arr) = event_val.as_array_mut() {
                removed += usize::from(drop_trs(arr).is_some());
            }
        }
    }
    if removed == 0 {
        return Ok(None);
    }
    if dry_run {
        return Ok(Some(format!(
            "would scrub {} trs entry/entries from {}",
            removed,
            path.display()
        )));
    }
    let pretty = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?;
    // The agent itself writes this file while it runs.
    crate::fs_atomic::write_if_unchanged(path, &content, &format!("{}\n", pretty))
        .map_err(|e| e.to_string())?;
    Ok(Some(format!(
        "scrubbed {} trs entry/entries from {}",
        removed,
        path.display()
    )))
}

/// Remove the sentinel-delimited block from a text file. When the whole
/// file was just our block, delete the file instead of leaving an empty one.
pub(crate) fn remove_between_sentinels(
    path: &Path,
    start: &str,
    end: &str,
    dry_run: bool,
) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !content.contains(start) {
        return Ok(None);
    }
    if dry_run {
        return Ok(Some(format!(
            "would remove trs block from {}",
            path.display()
        )));
    }
    let stripped = crate::output_saver::replace_between(&content, start, end, "");
    let trimmed = stripped.trim();
    if trimmed.is_empty() {
        fs::remove_file(path).map_err(|e| e.to_string())?;
        return Ok(Some(format!("removed empty {}", path.display())));
    }
    crate::fs_atomic::write_if_unchanged(path, &content, &format!("{}\n", trimmed))
        .map_err(|e| e.to_string())?;
    Ok(Some(format!("removed trs block from {}", path.display())))
}

pub(crate) fn delete_plugin_file(path: &Path, dry_run: bool) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    if dry_run {
        return Ok(Some(format!("would delete {}", path.display())));
    }
    fs::remove_file(path).map_err(|e| e.to_string())?;
    Ok(Some(format!("deleted {}", path.display())))
}

/// Take the trs rules out of a rules file, and delete it when nothing else is
/// left. `.windsurfrules` can hold the user's own rules next to them.
pub(crate) fn delete_rules_file(path: &Path, dry_run: bool) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    if !file_has_any_trs_marker(&content) {
        return Ok(None);
    }
    let rest = if is_own_rules_file(path) {
        String::new()
    } else {
        let range = plain_rules_range(&content)
            .ok_or("kept: cannot tell the trs rules from yours, remove them by hand")?;
        let (before, after) = (&content[..range.start], &content[range.end..]);
        [before.trim_end(), after.trim_start()].join("\n\n")
    };
    let keep = !rest.trim().is_empty();
    let (would, done) = match keep {
        true => ("would remove trs rules from", "removed trs rules from"),
        false => ("would delete", "deleted"),
    };
    if dry_run {
        return Ok(Some(format!("{would} {}", path.display())));
    }
    if keep {
        let rest = format!("{}\n", rest.trim());
        crate::fs_atomic::write_if_unchanged(path, &content, &rest).map_err(|e| e.to_string())?;
    } else {
        fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(Some(format!("{done} {}", path.display())))
}

pub(crate) fn remove_output_saver(agent_id: &str, dry_run: bool) -> Result<String, String> {
    if dry_run {
        config_of(agent_id)?;
        return Ok(format!("would remove output-saver block ({})", agent_id));
    }
    crate::output_saver::remove_agent(agent_id)
}

/// Asks the output saver itself, so a new agent there needs no path here.
pub(crate) fn has_output_saver_installed(agent_id: &str) -> bool {
    if matches!(scan_agent(agent_id), Status::AlreadyInstalled) {
        return true;
    }
    // A `trs.md` whose import line is gone is still ours to delete. And a file
    // that cannot be read may hold the block: removing it says so.
    let home = crate::tracker::home_dir();
    match crate::output_saver_core::resolve_target_with_home(agent_id, home.as_deref()) {
        Target::Imported { dir, .. } if dir.join(IMPORT_FILENAME).exists() => true,
        _ => config_of(agent_id).is_err(),
    }
}

/// The user's file that holds the block or its import line, if it is such a file.
fn config_of(agent_id: &str) -> Result<String, String> {
    let home = crate::tracker::home_dir();
    match crate::output_saver_core::resolve_target_with_home(agent_id, home.as_deref()) {
        Target::Imported { dir, root_file } => read_config(&dir.join(root_file)),
        Target::InlineFile { path } => read_config(&path),
        _ => Ok(String::new()),
    }
}

/// Remove the block from every agent that has it, except those in `skip`.
/// False if one could not be removed.
pub(crate) fn remove_every_output_saver(skip: &[&str], dry_run: bool) -> bool {
    let mut ok = true;
    for agent in AGENTS.iter().filter(|a| !skip.contains(&a.id)) {
        if has_output_saver_installed(agent.id) {
            ok &= remove_output_saver_of(agent, dry_run);
        }
    }
    ok
}

pub(crate) fn remove_output_saver_of(agent: &Agent, dry_run: bool) -> bool {
    match remove_output_saver(agent.id, dry_run) {
        Ok(msg) => println!("  - {}: {}", agent.display, msg),
        Err(e) => {
            eprintln!("  ! {} output-saver: {}", agent.display, e);
            return false;
        }
    }
    true
}

pub(crate) fn output_saver_agent_id(tool: &AiTool) -> Option<&'static str> {
    match tool {
        AiTool::Claude => Some("claude"),
        AiTool::Gemini => Some("gemini"),
        AiTool::Codex => Some("codex"),
        AiTool::Cursor => Some("cursor"),
        AiTool::Devin => Some("devin"),
        AiTool::Droid => Some("droid"),
        AiTool::OpenCode => Some("opencode"),
        AiTool::Kilo => Some("kilo"),
        AiTool::VsCode => Some("copilot"),
        AiTool::OpenClaw => Some("openclaw"),
        // Antigravity reads Gemini's trs.md: removing it for Antigravity
        // alone would take it from Gemini CLI too.
        _ => None,
    }
}

/// True when the file lives in one of our dedicated plugin dirs
/// (`…/plugins/trs/` for OpenClaw, `…/plugins/trs-rewrite/` for Hermes).
pub(crate) fn is_trs_plugin_dir_file(path: &Path) -> bool {
    let parent_name = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str());
    matches!(parent_name, Some("trs") | Some("trs-rewrite"))
        && path
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            == Some("plugins")
}

pub(crate) fn is_json(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}
