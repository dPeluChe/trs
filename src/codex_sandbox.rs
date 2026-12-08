//! Codex's default workspace sandbox blocks writes outside the project, so
//! the trs history was lost exactly as with Cursor (confirmed with
//! `codex sandbox -P :workspace` on 0.174). The legacy config takes extra
//! paths in `[sandbox_workspace_write] writable_roots`; permission profiles
//! (`default_permissions`) can't be extended without changing the user's
//! posture, so for those doctor prints the line to add instead.

use std::fs;
use std::path::{Path, PathBuf};

use toml_edit::{Array, DocumentMut, Item, Value};

use crate::ai_tool::AiTool;
use crate::doctor::Check;
use crate::sandbox_grant::same_dir;

const TABLE: &str = "sandbox_workspace_write";
const KEY: &str = "writable_roots";
/// The real config path for hints: `CODEX_HOME` may have moved it.
fn shown_config() -> String {
    config_file()
        .map(|p| crate::path_display::tilde(&p.to_string_lossy()))
        .unwrap_or_else(|| "~/.codex/config.toml".to_string())
}

pub(crate) fn hint() -> String {
    format!(
        "trs init codex --global (adds the trs dir to writable_roots in {})",
        shown_config()
    )
}

fn config_file() -> Option<PathBuf> {
    crate::rewrite_perm_codex::codex_home().map(|h| h.join("config.toml"))
}

fn read_doc(path: &Path) -> Result<DocumentMut, String> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if crate::rewrite_rules::is_missing(&e) => String::new(),
        Err(e) => return Err(format!("Cannot read {}: {}", path.display(), e)),
    };
    text.parse::<DocumentMut>().map_err(|e| {
        format!(
            "{} is not valid TOML, left untouched: {}",
            path.display(),
            e
        )
    })
}

fn roots(doc: &DocumentMut) -> Option<&Array> {
    doc.get(TABLE)?.as_table_like()?.get(KEY)?.as_array()
}

fn grants(doc: &DocumentMut, dir: &str) -> bool {
    roots(doc).is_some_and(|a| {
        a.iter()
            .any(|v| v.as_str().is_some_and(|p| same_dir(p, dir)))
    })
}

fn str_key<'a>(doc: &'a DocumentMut, key: &str) -> Option<&'a str> {
    doc.get(key).and_then(Item::as_str)
}

fn write_doc(path: &Path, doc: &DocumentMut) -> Result<(), String> {
    crate::init_install::ensure_parent(path)?;
    crate::fs_atomic::write_atomic(path, &doc.to_string())
        .map_err(|e| format!("Cannot write {}: {}", path.display(), e))
}

/// Add the trs dir to `writable_roots`. Skips a config that selects a
/// permission profile: Codex ignores the legacy table there.
pub(crate) fn allow_trs_dir(
    path: &Path,
    dir: &str,
    dry_run: bool,
) -> Result<Option<String>, String> {
    let mut doc = read_doc(path)?;
    if let Some(profile) = str_key(&doc, "default_permissions") {
        return Ok(Some(format!(
            "note: Codex uses the `{}` permission profile; trs did not change it (see trs doctor)",
            profile
        )));
    }
    if grants(&doc, dir) {
        return Ok(None);
    }
    let shown = crate::path_display::tilde(&path.to_string_lossy());
    if dry_run {
        return Ok(Some(format!(
            "would let the sandbox write {} ({})",
            dir, shown
        )));
    }
    let table = doc
        .entry(TABLE)
        .or_insert(toml_edit::table())
        .as_table_like_mut()
        .ok_or_else(|| format!("{} in {} is not a table, left untouched", TABLE, shown))?;
    let arr = table
        .entry(KEY)
        .or_insert(Item::Value(Value::Array(Array::new())))
        .as_array_mut()
        .ok_or_else(|| format!("{} in {} is not a list, left untouched", KEY, shown))?;
    arr.push(dir);
    write_doc(path, &doc)?;
    Ok(Some(format!("sandbox can write {} ({})", dir, shown)))
}

/// Undo `allow_trs_dir`; drops the list and the table when trs emptied them.
pub(crate) fn remove_trs_dir(
    path: &Path,
    dir: &str,
    dry_run: bool,
) -> Result<Option<String>, String> {
    let mut doc = read_doc(path)?;
    if !grants(&doc, dir) {
        return Ok(None);
    }
    let msg = format!(
        "{} from {}",
        dir,
        crate::path_display::tilde(&path.to_string_lossy())
    );
    if dry_run {
        return Ok(Some(msg));
    }
    if let Some(table) = doc.get_mut(TABLE).and_then(Item::as_table_like_mut) {
        if let Some(arr) = table.get_mut(KEY).and_then(Item::as_array_mut) {
            arr.retain(|v| !v.as_str().is_some_and(|p| same_dir(p, dir)));
            if arr.is_empty() {
                table.remove(KEY);
            }
        }
        if table.is_empty() {
            doc.remove(TABLE);
        }
    }
    write_doc(path, &doc)?;
    Ok(Some(msg))
}

pub(crate) fn after_install(dry_run: bool) -> Option<Result<String, String>> {
    let path = config_file()?;
    let dir = crate::sandbox_grant::trs_dir()?;
    allow_trs_dir(&path, &dir, dry_run).transpose()
}

pub(crate) fn on_uninstall(dry_run: bool) -> Option<Result<String, String>> {
    let path = config_file()?;
    let dir = crate::sandbox_grant::trs_dir()?;
    remove_trs_dir(&path, &dir, dry_run).transpose()
}

/// Doctor row when the global Codex hook is installed.
pub(crate) fn check() -> Option<Check> {
    if !crate::init::check_tool_in_scope(&AiTool::Codex, true) {
        return None;
    }
    let dir = crate::sandbox_grant::trs_dir()?;
    let user_path = config_file()?;
    let user = read_doc(&user_path).ok()?;
    // A repo's .codex/config.toml outranks the user file; `-p` at run time can't be seen.
    let project = std::env::current_dir()
        .ok()
        .map(|d| d.join(".codex").join("config.toml"))
        .filter(|p| *p != user_path)
        .and_then(|p| read_doc(&p).ok());
    let docs: Vec<&DocumentMut> = project.iter().chain([&user]).collect();
    let key = |k: &str| docs.iter().find_map(|d| str_key(d, k));
    let pass = || {
        Check::pass(
            "codex sandbox",
            "the Codex sandbox can write the trs history",
        )
    };
    let profile = key("default_permissions");
    let mode = key("sandbox_mode");
    if profile == Some(":danger-full-access")
        || (profile.is_none() && mode == Some("danger-full-access"))
    {
        return Some(Check::pass("codex sandbox", "Codex runs without a sandbox"));
    }
    if profile.is_none() && mode == Some("read-only") {
        return Some(
            Check::warn(
                "codex sandbox",
                "Codex's read-only sandbox blocks the trs history",
            )
            .with_hint(format!(
                "sandbox_mode = \"workspace-write\" in {}, then trs init codex --global",
                shown_config()
            )),
        );
    }
    let (granted, hint) = match profile {
        Some(p) => {
            let granted = docs.iter().any(|doc| {
                doc.get("permissions")
                    .and_then(|t| t.get(p))
                    .and_then(|t| t.get("filesystem"))
                    .and_then(Item::as_table_like)
                    .is_some_and(|t| {
                        t.iter().any(|(k, v)| {
                            (same_dir(k, &dir) || same_dir(k, "~/.trs"))
                                && v.as_str() == Some("write")
                        })
                    })
            });
            (granted, profile_hint(p, &dir))
        }
        None => (docs.iter().any(|d| grants(d, &dir)), hint()),
    };
    Some(if granted {
        pass()
    } else {
        Check::warn(
            "codex sandbox",
            "sandboxed Codex commands are compressed but not logged to the history",
        )
        .with_hint(hint)
    })
}

/// Built-in profiles (`:workspace`) can't take entries; a custom one extends them.
fn profile_hint(profile: &str, dir: &str) -> String {
    if profile.starts_with(':') {
        format!(
            "in {} set default_permissions = \"trs\" and add [permissions.trs] extends = \"{}\" with [permissions.trs.filesystem] \"{}\" = \"write\"",
            shown_config(), profile, dir
        )
    } else {
        format!(
            "add \"{}\" = \"write\" under [permissions.{}.filesystem] in {}",
            dir,
            profile,
            shown_config()
        )
    }
}

#[cfg(test)]
#[path = "codex_sandbox_tests.rs"]
mod tests;
