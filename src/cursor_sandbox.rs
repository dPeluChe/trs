//! Cursor (Grok Build desktop) runs agent commands in a sandbox that can
//! only write inside the workspace, so trs compressed fine but every history
//! write failed silently. `~/.cursor/sandbox.json` `additionalReadwritePaths`
//! lets the sandbox write the trs dir (docs.grok.com sandbox.json reference).
//! Verified on macOS; the Windows sandbox and its path matching are unverified.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::doctor::Check;

const KEY: &str = "additionalReadwritePaths";

/// Set in sandboxed child processes by Cursor / Grok Build.
pub(crate) fn inside_sandbox() -> bool {
    std::env::var_os("CURSOR_SANDBOX").is_some()
}

fn sandbox_file(home: &Path) -> PathBuf {
    home.join(".cursor").join("sandbox.json")
}

pub(crate) fn trs_dir_str() -> Option<String> {
    crate::tracker::trs_dir().map(|p| p.to_string_lossy().into_owned())
}

fn read_object(path: &Path) -> Result<Map<String, Value>, String> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(m)) => Ok(m),
        Ok(_) => Err("not a JSON object, left untouched".to_string()),
        Err(e) => Err(format!("invalid JSON, left untouched: {}", e)),
    }
}

/// Every entry as written, so a value trs does not understand survives a rewrite.
fn entries(obj: &Map<String, Value>) -> Vec<Value> {
    obj.get(KEY)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `/Users/me/.trs/` and `/Users/me/.trs` name the same dir.
fn is_dir(v: &Value, dir: &str) -> bool {
    let trim = |s: &str| s.trim_end_matches(['/', '\\']).to_string();
    v.as_str().is_some_and(|p| trim(p) == trim(dir))
}

fn grants(obj: &Map<String, Value>, dir: &str) -> bool {
    entries(obj).iter().any(|v| is_dir(v, dir))
}

fn write_object(path: &Path, obj: &Map<String, Value>) -> Result<(), String> {
    let text =
        serde_json::to_string_pretty(&Value::Object(obj.clone())).map_err(|e| e.to_string())?;
    fs::write(path, text + "\n").map_err(|e| e.to_string())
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
    let mut paths = entries(&obj);
    paths.push(Value::from(dir));
    obj.insert(KEY.to_string(), Value::Array(paths));
    crate::init_install::ensure_parent(&path)?;
    write_object(&path, &obj)?;
    Ok(Some(format!("sandbox can write {} ({})", dir, shown)))
}

/// `trs init cursor --global` step; a failure here never fails the hook install.
pub(crate) fn after_install(dry_run: bool) {
    let (Ok(home), Some(dir)) = (crate::init::home_dir(), trs_dir_str()) else {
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
    if !path.exists() {
        return Ok(None);
    }
    let mut obj = read_object(&path)?;
    if !grants(&obj, dir) {
        return Ok(None);
    }
    let shown = crate::path_display::tilde(&path.to_string_lossy());
    if dry_run {
        return Ok(Some(format!("{} from {}", dir, shown)));
    }
    let rest: Vec<Value> = entries(&obj)
        .into_iter()
        .filter(|v| !is_dir(v, dir))
        .collect();
    if rest.is_empty() {
        obj.remove(KEY);
    } else {
        obj.insert(KEY.to_string(), Value::Array(rest));
    }
    if obj.is_empty() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    } else {
        write_object(&path, &obj)?;
    }
    Ok(Some(format!("{} from {}", dir, shown)))
}

fn has_hook(cursor_dir: &Path) -> bool {
    fs::read_to_string(cursor_dir.join("hooks.json"))
        .map(|t| t.contains("trs rewrite"))
        .unwrap_or(false)
}

/// Doctor row when a Cursor hook is installed, global or in this project: a
/// project hook runs in the same sandbox. Either sandbox.json can grant it.
pub(crate) fn check() -> Option<Check> {
    let home = crate::init::home_dir().ok()?;
    let project = Path::new(".cursor");
    if !has_hook(&home.join(".cursor")) && !has_hook(project) {
        return None;
    }
    let dir = trs_dir_str()?;
    let allowed = [sandbox_file(&home), project.join("sandbox.json")]
        .iter()
        .any(|f| read_object(f).map(|o| grants(&o, &dir)).unwrap_or(false));
    Some(if allowed {
        Check::pass("cursor sandbox", "agent sandbox can write the trs history")
    } else {
        Check::warn(
            "cursor sandbox",
            "sandboxed Cursor commands are compressed but not logged to the history",
        )
        .with_hint("trs init cursor --global (adds the trs dir to ~/.cursor/sandbox.json)")
    })
}

#[cfg(test)]
#[path = "cursor_sandbox_tests.rs"]
mod tests;
