//! Installing the rules blocks: the prose trs splices into files it does not
//! own (`AGENTS.md`, `GEMINI.md`, `.windsurfrules`). Kept apart from the hook
//! and plugin writers next door, which merge JSON and own whole files.
//!
//! Every writer here refreshes on drift. A block that installs once and then
//! freezes is worse than no block: the text ships a fix and reaches nobody,
//! and the stale copy can end up contradicting the block beside it.

use std::fs;
use std::path::{Path, PathBuf};

use crate::init::{file_has_any_trs_marker, has_trs_marker, home_dir, AiTool, InstallOpts};
use crate::init_templates::{
    ANTIGRAVITY_RULES_SECTION, ANTIGRAVITY_RULES_SENTINEL_END, ANTIGRAVITY_RULES_SENTINEL_START,
    CODEX_AGENTS_SECTION, CODEX_AGENTS_SENTINEL_END, CODEX_AGENTS_SENTINEL_START, CODEX_HOOKS,
};

use crate::init_install::{ensure_parent, merge_json_hook};

/// The heading a pre-sentinel trs rules block opens with. Specific enough to
/// tell an old block apart from a file that merely mentions trs.
const LEGACY_RULES_HEADING: &str = "## Terminal Output Optimization";

/// Global-only step after the AGENTS.md row: the PreToolUse rewrite hook
/// (applied by codex-cli 0.134 and newer).
pub(crate) fn install_codex_hook(opts: InstallOpts) -> bool {
    match codex_hook_step(opts) {
        Some(Ok(msg)) => crate::init::detail_row(&msg),
        Some(Err(e)) => {
            eprintln!("  warning: {}", e);
            return false;
        }
        None => {}
    }
    true
}

/// Write `trs.md` (output-saver + input-rewrite rules) for agents that load
/// it via an `@import` line (Claude Code, Gemini CLI). No-op for other agents.
pub(crate) fn install_trs_md_for(tool: &AiTool, quiet: bool) {
    let agent_id = match tool {
        AiTool::Claude => "claude",
        AiTool::Gemini => "gemini",
        _ => return,
    };
    match crate::output_saver::install_agent(agent_id) {
        // In batch mode the agent already has its own aligned row; the trs.md
        // write is an implementation detail, so stay silent unless it fails.
        Ok(msg) => {
            if !quiet {
                println!("  trs.md: {}", msg);
            }
        }
        Err(e) => eprintln!("  note: trs.md install failed for {}: {}", tool.name(), e),
    }
}

fn codex_hook_step(opts: InstallOpts) -> Option<Result<String, String>> {
    let codex_dir = crate::codex::dir(&home_dir().ok()?);
    let hooks_path = codex_dir.join("hooks.json");
    Some(
        merge_json_hook(&codex_dir, &hooks_path, CODEX_HOOKS, opts)
            .map(|msg| format!("hook {}", msg))
            .map_err(|e| format!("could not install codex hook: {}", e)),
    )
}

pub(crate) fn install_codex_agents(opts: InstallOpts) -> Result<String, String> {
    let path = if opts.global {
        crate::codex::dir(&home_dir()?).join("AGENTS.md")
    } else {
        PathBuf::from("AGENTS.md")
    };
    let rules_msg = write_agents_md_block(&path, opts)?;

    // Compose the output-saver reply-brevity rules as their own
    // sentinel-managed block instead of embedding a (sentinel-less) copy in
    // CODEX_AGENTS_SECTION. The installer is idempotent — re-runs replace the
    // block in place — so `trs init codex` + `trs output-saver --install`
    // can run in any order without duplicating it. Global only: the
    // output-saver installer targets ~/.codex/AGENTS.md.
    if opts.global && !opts.dry_run {
        if let Err(e) = crate::output_saver::install_agent("codex") {
            eprintln!("  note: output-saver block install failed: {}", e);
        }
    }
    Ok(rules_msg)
}

/// Swap the text between two sentinels for the current template, leaving
/// every byte outside them exactly as it was.
///
/// Deliberately not `output_saver_core::replace_between`: that one collapses
/// the newlines after the closing sentinel, which is right for the block it
/// owns and wrong here. This file holds two trs blocks plus the user's own
/// rules, and eating the blank line between them runs three separate sets of
/// instructions together into one wall of prose.
///
/// Returns None when there is no sentinel pair to replace.
pub(crate) fn refresh_sentinel_block(
    content: &str,
    start: &str,
    end: &str,
    block: &str,
) -> Option<String> {
    // Exactly one of each, or refuse. `find` would otherwise pair the FIRST
    // start with the FIRST end after it without checking they belong to the
    // same block, and replace everything between. A user who documents trs in
    // their own rules file (a fenced example containing the marker) would have
    // every line between that example and the real block silently deleted.
    //
    // Two well-formed blocks also land here: that is what the backticked-marker
    // bug produced in the field, and refreshing only the first while leaving
    // the second stale is a half-fix that reports success. Declining says so.
    if content.matches(start).count() != 1 || content.matches(end).count() != 1 {
        return None;
    }
    let s = content.find(start)?;
    let e = content[s..].find(end).map(|pos| s + pos + end.len())?;
    // A start after its end means the pair is not a block; leave it alone.
    if e <= s {
        return None;
    }
    let updated = format!("{}{}{}", &content[..s], block, &content[e..]);
    Some(crate::text_util::with_endings_of(content, updated))
}

/// Append the trs sentinel block to an `AGENTS.md`. Shared write path for
/// Codex (project + global) and Zed (project only) — one template, no copies.
fn write_agents_md_block(path: &Path, opts: InstallOpts) -> Result<String, String> {
    if path.exists() {
        let content = crate::fs_atomic::read_config(path)?;

        // Sentinel block present: refresh it when the template moved, the way
        // the plugin installer already does. Without this a rules-text fix
        // never reaches anyone who installed before it, and `--force` does not
        // help either. That is not hypothetical: after the em-dash sweep,
        // installed blocks kept using em dashes while the output-saver block
        // sitting 50 lines above them told the agent never to write one.
        if let Some(updated) = refresh_sentinel_block(
            &content,
            CODEX_AGENTS_SENTINEL_START,
            CODEX_AGENTS_SENTINEL_END,
            CODEX_AGENTS_SECTION.trim(),
        ) {
            if updated == content {
                return Ok(format!("{} (already configured)", path.display()));
            }
            if opts.dry_run {
                return Ok(format!(
                    "{} (would refresh trs rules block)",
                    path.display()
                ));
            }
            crate::fs_atomic::write_if_unchanged(path, &content, &updated)
                .map_err(|e| e.to_string())?;
            return Ok(format!("{} (refreshed)", path.display()));
        }

        // A block from before the sentinels existed, recognised by the
        // section's own heading rather than by "is trs mentioned anywhere".
        // The crate-wide marker also matches `trs rewrite`, which any AGENTS.md
        // that merely documents trs contains, including this repo's own: that
        // turned a vague message into a confident wrong diagnosis.
        if content.contains(LEGACY_RULES_HEADING) {
            // Its end cannot be located reliably, so report rather than guess
            // at a delete: a bad cut here eats the user's own instructions.
            return Ok(format!(
                "{} (already configured; a trs rules block from before the sentinels is in there, \
                 look for \"{}\" and delete through the end of that section)",
                path.display(),
                LEGACY_RULES_HEADING
            ));
        }
        if file_has_any_trs_marker(&content) {
            return Ok(format!("{} (already configured)", path.display()));
        }
        if opts.dry_run {
            return Ok(format!("{} (would append trs rules block)", path.display()));
        }
        ensure_parent(path)?;
        let updated = format!("{}\n{}", content, CODEX_AGENTS_SECTION);
        crate::fs_atomic::write_if_unchanged(path, &content, &updated)
            .map_err(|e| e.to_string())?;
        return Ok(path.display().to_string());
    }
    if opts.dry_run {
        return Ok(format!("{} (would create with trs rules)", path.display()));
    }
    ensure_parent(path)?;
    fs::write(path, CODEX_AGENTS_SECTION.trim()).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

/// Zed Agent Panel — rules-only. The native agent reads the project
/// `AGENTS.md` as always-on instructions (no tool hooks: zed#52688), so the
/// sentinel block IS the integration. ACP external agents (Claude Code,
/// Codex, Gemini CLI, OpenCode) are covered by their own trs hooks.
pub(crate) fn install_zed_agents(opts: InstallOpts) -> Result<String, String> {
    write_agents_md_block(Path::new("AGENTS.md"), opts)
}

/// Append the Antigravity rules block to `~/.gemini/GEMINI.md`. Shared by
/// both Antigravity IDE and Antigravity CLI (`agy`) — same target file.
///
/// Idempotent against the antigravity rules sentinel + general trs marker.
pub(crate) fn install_antigravity_rules(opts: InstallOpts) -> Result<String, String> {
    let path = home_dir()?.join(".gemini").join("GEMINI.md");

    if path.exists() {
        let content = crate::fs_atomic::read_config(&path)?;

        // Same refresh-on-drift the codex block gets. The fuzzy marker used to
        // be checked FIRST here, so a file with a perfectly good sentinel pair
        // never reached the comparison and its block stayed frozen forever.
        if let Some(updated) = refresh_sentinel_block(
            &content,
            ANTIGRAVITY_RULES_SENTINEL_START,
            ANTIGRAVITY_RULES_SENTINEL_END,
            ANTIGRAVITY_RULES_SECTION.trim(),
        ) {
            if updated == content {
                return Ok(format!("{} (already configured)", path.display()));
            }
            if opts.dry_run {
                return Ok(format!(
                    "{} (would refresh trs rules block)",
                    path.display()
                ));
            }
            crate::fs_atomic::write_if_unchanged(&path, &content, &updated)
                .map_err(|e| e.to_string())?;
            return Ok(format!("{} (refreshed)", path.display()));
        }

        if file_has_any_trs_marker(&content) {
            return Ok(format!("{} (already configured)", path.display()));
        }
        if opts.dry_run {
            return Ok(format!(
                "{} (would append Antigravity trs rules block)",
                path.display()
            ));
        }
        ensure_parent(&path)?;
        let updated = format!("{}\n{}", content, ANTIGRAVITY_RULES_SECTION);
        crate::fs_atomic::write_if_unchanged(&path, &content, &updated)
            .map_err(|e| e.to_string())?;
    } else {
        if opts.dry_run {
            return Ok(format!(
                "{} (would create with Antigravity trs rules)",
                path.display()
            ));
        }
        ensure_parent(&path)?;
        fs::write(&path, ANTIGRAVITY_RULES_SECTION.trim()).map_err(|e| e.to_string())?;
    }
    Ok(path.display().to_string())
}

/// The trs rules in a file without sentinels: every version since 0.5.5 opens
/// with this heading and closes with this line. None when either is missing.
pub(crate) fn plain_rules_range(content: &str) -> Option<std::ops::Range<usize>> {
    const CLOSING: &str = "Reference: https://github.com/dPeluChe/trs";
    let start = match content.starts_with("# trs (") {
        true => 0,
        false => content.find("\n# trs (")? + 1,
    };
    let end = start + content[start..].find(CLOSING)? + CLOSING.len();
    // A second heading before that line: the first copy lost its end, and the
    // text between the two may be the user's.
    let twice = content[start + 1..end].contains("\n# trs (");
    (!twice).then_some(start..end)
}

/// `.devin/rules/trs.md`: trs creates it whole, so no text in it is the user's.
pub(crate) fn is_own_rules_file(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "trs.md")
}

/// Install a rules/instructions file (Devin, Windsurf). Project-local
/// only: rules tools lack a global equivalent. In a file that exists, trs
/// adds or refreshes its own part and leaves the rest as it is.
pub(crate) fn install_rules(
    path_rel: &str,
    content: &str,
    opts: InstallOpts,
) -> Result<String, String> {
    let path = PathBuf::from(path_rel);
    if path.exists() {
        let existing = crate::fs_atomic::read_config(&path)?;
        let own = is_own_rules_file(&path);
        let (updated, action) = if !has_trs_marker(&existing) && !own {
            let joined = format!("{}\n\n{}", existing.trim_end(), content.trim_start());
            (joined, "append")
        } else if own {
            (content.trim_start().to_string(), "refresh")
        } else if let Some(range) = plain_rules_range(&existing) {
            let mut text = existing.clone();
            text.replace_range(range, content.trim());
            (text, "refresh")
        } else {
            (existing.clone(), "refresh")
        };
        if updated == existing {
            return Ok(format!("{} (already configured)", path.display()));
        }
        if opts.dry_run {
            return Ok(format!("{} (would {action} trs rules)", path.display()));
        }
        crate::fs_atomic::write_if_unchanged(&path, &existing, &updated)
            .map_err(|e| e.to_string())?;
    } else {
        if opts.dry_run {
            return Ok(format!("{} (would create with trs rules)", path.display()));
        }
        ensure_parent(&path)?;
        fs::write(&path, content.trim_start()).map_err(|e| e.to_string())?;
    }
    Ok(path.display().to_string())
}

#[cfg(test)]
#[path = "init_install_rules_tests.rs"]
mod tests;

/// What state a managed rules block is in on disk. `trs doctor` reports these;
/// nothing here writes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RulesBlock {
    /// No trs rules block, and no sign there ever was one.
    Absent,
    /// Present and byte-identical to the template this binary ships.
    Current,
    /// Present but written by an older binary. `trs init` refreshes it.
    Drifted,
    /// More than one marker pair. Refresh refuses to touch this rather than
    /// risk splicing across two blocks, so it needs a human.
    Duplicated,
    /// Prose from before the sentinels existed. Its end cannot be located,
    /// so it also needs a human.
    Legacy,
}

fn block_status(path: &Path, start: &str, end: &str, section: &str) -> RulesBlock {
    let Ok(content) = fs::read_to_string(path) else {
        return RulesBlock::Absent;
    };
    if content.matches(start).count() > 1 || content.matches(end).count() > 1 {
        return RulesBlock::Duplicated;
    }
    match refresh_sentinel_block(&content, start, end, section.trim()) {
        Some(updated) if updated == content => RulesBlock::Current,
        Some(_) => RulesBlock::Drifted,
        None if content.contains(LEGACY_RULES_HEADING) => RulesBlock::Legacy,
        None => RulesBlock::Absent,
    }
}

/// The global rules blocks trs manages, with the state of each. Used by
/// `trs doctor`: a block that installs once and then freezes is invisible
/// otherwise, which is how one sat contradicting its neighbour for weeks.
pub(crate) fn global_rules_blocks() -> Vec<(&'static str, PathBuf, RulesBlock)> {
    let Ok(home) = home_dir() else {
        return Vec::new();
    };
    let targets: [(&str, PathBuf, &str, &str, &str); 2] = [
        (
            "Codex",
            crate::codex::dir(&home).join("AGENTS.md"),
            CODEX_AGENTS_SENTINEL_START,
            CODEX_AGENTS_SENTINEL_END,
            CODEX_AGENTS_SECTION,
        ),
        (
            "Antigravity",
            home.join(".gemini").join("GEMINI.md"),
            ANTIGRAVITY_RULES_SENTINEL_START,
            ANTIGRAVITY_RULES_SENTINEL_END,
            ANTIGRAVITY_RULES_SECTION,
        ),
    ];
    targets
        .into_iter()
        .map(|(name, path, start, end, section)| {
            let status = block_status(&path, start, end, section);
            (name, path, status)
        })
        .collect()
}
