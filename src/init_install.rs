//! `trs init` write-paths. Each entry point returns the destination path
//! on success (suffix `(already configured)` when the file was a no-op).
//! All paths honor `opts.dry_run` — they preview instead of writing.

use std::fs;
use std::path::Path;

use crate::hook_json::{contains_trs_rewrite, drop_trs};
use crate::init::{has_trs_marker, home_dir, HookSpec, InstallOpts};
use crate::init_collision;

/// What one install did. The summary counts these, so a row and the total agree.
#[derive(PartialEq)]
pub(crate) enum Outcome {
    Installed,
    Refreshed,
    Unchanged,
    Failed,
}

impl Outcome {
    pub(crate) fn from_row(row: &str) -> Self {
        if row.contains("(already configured") {
            Self::Unchanged
        } else if row.contains("(refreshed)") || row.contains("(would refresh") {
            Self::Refreshed
        } else {
            Self::Installed
        }
    }
}

/// Install via the data-driven `HookSpec`. JSON targets merge; non-JSON
/// targets create-only (refuse to overwrite foreign content).
pub(crate) fn install_from_spec(spec: &HookSpec, opts: InstallOpts) -> Result<String, String> {
    if opts.global {
        if let Some(global_dir) = spec.global_dir {
            let home = home_dir()?;
            let dir = crate::agent_home::path(&home, global_dir);
            let path = dir.join(spec.filename);
            return write_hook(&dir, &path, spec.content, opts);
        }
        eprintln!("note: --global not supported for this tool, installing locally instead");
    }
    let path = Path::new(spec.local_file);
    let dir = path.parent().unwrap_or(Path::new("."));
    write_hook(dir, path, spec.content, opts)
}

pub(crate) fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {}", parent.display(), e))?;
    }
    Ok(())
}

/// Stable marker identifying a trs-authored plugin file (OpenCode/Kilo).
/// Deliberately short: the rest of that template line changed when the copy
/// dropped em dashes, so matching the prefix still recognizes plugins written
/// by older versions and refreshes them instead of erroring on "other config".
const TRS_PLUGIN_MARKER: &str = "trs plugin";

/// Embed the absolute path only for a known install channel (or a plain
/// system/linuxbrew bin dir): a dev `target/` build keeps the bare `trs`.
fn resolve_trs_invocation(content: &str) -> String {
    // Windows keeps the bare name: cmd.exe does not read single quotes, and
    // install.ps1 and npm put trs on the PATH.
    let Some(exe) = std::env::current_exe().ok().filter(|_| !cfg!(windows)) else {
        return content.to_string();
    };
    let path = exe.to_string_lossy().into_owned();
    let known = crate::upgrade::detect_install_method(Some(&exe))
        != crate::upgrade::InstallMethod::Unknown
        || ["/usr/local/bin/", "/home/linuxbrew/"]
            .iter()
            .any(|p| path.starts_with(p));
    match quoted_path(&path).filter(|_| known) {
        Some(bin) => substitute_trs_invocation(content, &bin),
        None => content.to_string(),
    }
}

/// `path` for a shell command inside a JSON string. None when it has something
/// that single quotes or JSON would not keep as it is.
fn quoted_path(path: &str) -> Option<String> {
    let plain = |c: char| c.is_alphanumeric() || "/._-+@".contains(c);
    if path.chars().all(plain) {
        Some(path.to_string())
    } else if path.contains(|c: char| "'\"\\".contains(c) || c.is_control()) {
        None
    } else {
        Some(format!("'{path}'"))
    }
}

fn substitute_trs_invocation(content: &str, bin: &str) -> String {
    content.replace("\"trs rewrite", &format!("\"{bin} rewrite"))
}

/// Route hook installs by file type. JSON → merge with existing user hooks;
/// non-JSON (plugin .ts) → create, or refresh our own file on drift; never
/// clobber foreign content.
fn write_hook(dir: &Path, path: &Path, content: &str, opts: InstallOpts) -> Result<String, String> {
    let is_json = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));

    if is_json {
        return merge_json_hook(dir, path, content, opts);
    }

    if path.exists() {
        let existing = fs::read_to_string(path).unwrap_or_default();
        let is_ours = has_trs_marker(&existing) || existing.contains(TRS_PLUGIN_MARKER);
        if is_ours {
            if existing == content {
                return Ok(format!("{} (already configured)", path.display()));
            }
            // Our file but stale (older template) — refresh it so fixes like
            // the #53 Windows plugin land on re-init without --force.
            if opts.dry_run {
                return Ok(format!("{} (would refresh trs plugin)", path.display()));
            }
            crate::fs_atomic::write_atomic(path, content)
                .map_err(|e| format!("Cannot write {}: {}", path.display(), e))?;
            return Ok(format!("{} (refreshed)", path.display()));
        }
        return Err(format!(
            "{} exists with other config.\n  Back up and re-run `trs init` to replace.",
            path.display()
        ));
    }
    if opts.dry_run {
        return Ok(format!("{} (would create)", path.display()));
    }
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {}", dir.display(), e))?;
    crate::fs_atomic::write_atomic(path, content)
        .map_err(|e| format!("Cannot write {}: {}", path.display(), e))?;
    Ok(path.display().to_string())
}

/// Merge the `hooks` section from `template` into `path`, preserving other
/// keys (model, auth, permissions) and any user-added hooks that don't
/// reference `trs rewrite`. Idempotent: re-running with the same template
/// is a no-op.
pub(crate) fn merge_json_hook(
    dir: &Path,
    path: &Path,
    template: &str,
    opts: InstallOpts,
) -> Result<String, String> {
    // GUI-launched agents can lack the install dir on PATH.
    let template = &resolve_trs_invocation(template);
    let replace = opts.replace;
    let template_value: serde_json::Value = serde_json::from_str(template)
        .map_err(|e| format!("internal: template JSON invalid: {}", e))?;
    let template_hooks = template_value
        .get("hooks")
        .ok_or_else(|| "internal: template has no `hooks` key".to_string())?;

    let base = fs::read_to_string(path).unwrap_or_default();
    let mut root = if path.exists() {
        let content = base.trim_start_matches('\u{feff}');
        if content.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(content).map_err(|e| {
                format!(
                    "{} is not valid JSON ({}). Fix it manually or back up and re-run.",
                    path.display(),
                    e
                )
            })?
        }
    } else {
        serde_json::json!({})
    };

    let before = root.clone();

    let Some(root_obj) = root.as_object_mut() else {
        return Err(format!("{} root is not a JSON object", path.display()));
    };

    // Keys a new file needs besides `hooks` (Trae's `version`).
    if let Some(tmpl) = template_value.as_object() {
        for (key, value) in tmpl.iter().filter(|(k, _)| *k != "hooks") {
            root_obj.entry(key.clone()).or_insert_with(|| value.clone());
        }
    }

    let existing_hooks = root_obj
        .entry("hooks".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let Some(existing_hooks_obj) = existing_hooks.as_object_mut() else {
        return Err(format!(
            "{} has a `hooks` key that is not an object",
            path.display()
        ));
    };

    let Some(template_hooks_obj) = template_hooks.as_object() else {
        return Err("internal: template `hooks` is not an object".into());
    };

    // Sweep across every event before re-inserting from the template:
    // templates can migrate event between releases (Cursor moved
    // beforeShellExecution → preToolUse) and we don't want orphans.
    // User entries that don't reference `trs rewrite` are preserved.
    let mut places = std::collections::HashMap::new();
    for (event, event_val) in existing_hooks_obj.iter_mut() {
        if let Some(arr) = event_val.as_array_mut() {
            if replace {
                arr.retain(|e| contains_trs_rewrite(e) || !init_collision::is_competitor_hook(e));
            }
            if let Some(at) = drop_trs(arr) {
                places.insert(event.clone(), at);
            }
        }
    }

    for (event, tmpl_entries) in template_hooks_obj {
        let event_arr = existing_hooks_obj
            .entry(event.clone())
            .or_insert_with(|| serde_json::json!([]));
        let Some(event_arr_mut) = event_arr.as_array_mut() else {
            return Err(format!(
                "{} has `hooks.{}` that is not an array",
                path.display(),
                event
            ));
        };
        if let Some(tmpl_arr) = tmpl_entries.as_array() {
            let at = places.get(event).copied().unwrap_or(event_arr_mut.len());
            event_arr_mut.splice(at..at, tmpl_arr.iter().cloned());
        }
    }

    if path.exists() && before == root {
        return Ok(format!("{} (already configured)", path.display()));
    }

    if opts.dry_run {
        let verb = if path.exists() {
            "would merge trs hook entries into"
        } else {
            "would create with trs hook"
        };
        return Ok(format!("{} ({})", path.display(), verb));
    }
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {}", dir.display(), e))?;
    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    let text = format!("{}\n", pretty);
    if path.exists() {
        crate::fs_atomic::write_if_unchanged(path, &base, &text)
    } else {
        crate::fs_atomic::write_atomic(path, &text)
    }
    .map_err(|e| format!("Cannot write {}: {}", path.display(), e))?;
    Ok(path.display().to_string())
}

#[cfg(test)]
#[path = "init_install_tests.rs"]
mod tests;
