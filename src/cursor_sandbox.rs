//! Cursor (Grok Build desktop) runs agent commands in a sandbox that can
//! only write inside the workspace, so trs compressed fine but every history
//! write failed silently. `~/.cursor/sandbox.json` `additionalReadwritePaths`
//! lets the sandbox write the trs dir (docs.grok.com sandbox.json reference).
//! Verified on macOS; the Windows sandbox and its path matching are unverified.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::ai_tool::AiTool;
use crate::doctor::Check;

const KEY: &str = "additionalReadwritePaths";
pub(crate) const HINT: &str =
    "trs init cursor --global (adds the trs dir to ~/.cursor/sandbox.json)";

/// Set in sandboxed child processes by Cursor / Grok Build.
pub(crate) fn inside_sandbox() -> bool {
    std::env::var_os("CURSOR_SANDBOX").is_some()
}

fn sandbox_file(home: &Path) -> PathBuf {
    home.join(".cursor").join("sandbox.json")
}

fn target() -> Option<(PathBuf, String)> {
    let home = crate::init::home_dir().ok()?;
    let dir = crate::tracker::trs_dir()?;
    Some((home, dir.to_string_lossy().into_owned()))
}

fn read_object(path: &Path) -> Result<Map<String, Value>, String> {
    match crate::init_install_plugins::read_json_or_empty(path)? {
        Value::Object(m) => Ok(m),
        _ => Err(format!(
            "{} is not a JSON object, left untouched",
            path.display()
        )),
    }
}

/// `/Users/me/.trs/` and `/Users/me/.trs` name the same dir.
fn is_dir(v: &Value, dir: &str) -> bool {
    let trim = |s: &str| s.trim_end_matches(['/', '\\']).len();
    v.as_str().is_some_and(|p| p[..trim(p)] == dir[..trim(dir)])
}

fn grants(obj: &Map<String, Value>, dir: &str) -> bool {
    obj.get(KEY)
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|v| is_dir(v, dir)))
}

fn write_object(path: &Path, obj: &Map<String, Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(obj).map_err(|e| e.to_string())?;
    crate::fs_atomic::write_atomic(path, &(text + "\n"))
        .map_err(|e| format!("Cannot write {}: {}", path.display(), e))
}

/// Add the trs dir to the per-user sandbox file. `Ok(None)` when it is
/// already there; `Ok(Some(msg))` describes the change (or would-be change).
pub(crate) fn allow_trs_dir(
    home: &Path,
    dir: &str,
    dry_run: bool,
) -> Result<Option<String>, String> {
    let path = sandbox_file(home);
    let mut obj = read_object(&path)?;
    if grants(&obj, dir) {
        return Ok(None);
    }
    let shown = crate::path_display::tilde(&path.to_string_lossy());
    if dry_run {
        return Ok(Some(format!(
            "would let the sandbox write {} ({})",
            dir, shown
        )));
    }
    match obj.get_mut(KEY).and_then(Value::as_array_mut) {
        Some(a) => a.push(Value::from(dir)),
        None => {
            obj.insert(KEY.to_string(), Value::from(vec![dir]));
        }
    }
    crate::init_install::ensure_parent(&path)?;
    write_object(&path, &obj)?;
    Ok(Some(format!("sandbox can write {} ({})", dir, shown)))
}

/// `trs init cursor --global` step; a failure here never fails the hook install.
pub(crate) fn after_install(dry_run: bool) {
    let Some((home, dir)) = target() else {
        return;
    };
    match allow_trs_dir(&home, &dir, dry_run) {
        Ok(Some(msg)) => println!("  {}", msg),
        Ok(None) => {}
        Err(e) => eprintln!("  warning: ~/.cursor/sandbox.json: {}", e),
    }
}

/// Undo `allow_trs_dir`. Deletes the file only when nothing else is left in it.
pub(crate) fn remove_trs_dir(
    home: &Path,
    dir: &str,
    dry_run: bool,
) -> Result<Option<String>, String> {
    let path = sandbox_file(home);
    let mut obj = read_object(&path)?;
    if !grants(&obj, dir) {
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
    if let Some(a) = obj.get_mut(KEY).and_then(Value::as_array_mut) {
        a.retain(|v| !is_dir(v, dir));
        if a.is_empty() {
            obj.remove(KEY);
        }
    }
    if obj.is_empty() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    } else {
        write_object(&path, &obj)?;
    }
    Ok(Some(msg))
}

/// `trs uninstall cursor` step, mirroring `after_install`.
pub(crate) fn on_uninstall(dry_run: bool) -> Option<Result<String, String>> {
    let (home, dir) = target()?;
    remove_trs_dir(&home, &dir, dry_run).transpose()
}

/// Doctor row when a Cursor hook is installed, global or in this project: a
/// project hook runs in the same sandbox. Either sandbox.json can grant it.
pub(crate) fn check() -> Option<Check> {
    let tool = AiTool::Cursor;
    if !crate::init::check_tool_in_scope(&tool, true)
        && !crate::init::check_tool_in_scope(&tool, false)
    {
        return None;
    }
    let (home, dir) = target()?;
    let allowed = [
        sandbox_file(&home),
        Path::new(".cursor").join("sandbox.json"),
    ]
    .iter()
    .any(|f| read_object(f).is_ok_and(|o| grants(&o, &dir)));
    Some(if allowed {
        Check::pass("cursor sandbox", "agent sandbox can write the trs history")
    } else {
        Check::warn(
            "cursor sandbox",
            "sandboxed Cursor commands are compressed but not logged to the history",
        )
        .with_hint(HINT)
    })
}

#[cfg(test)]
#[path = "cursor_sandbox_tests.rs"]
mod tests;
