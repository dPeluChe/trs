//! trs's own entries inside a hooks file the user also edits.

use std::path::Path;

use serde_json::{Map, Value};

/// The hook command in every form the installer writes: `trs rewrite`,
/// `C:/x/trs.exe rewrite`, `'/a dir/trs' rewrite`.
pub(crate) fn is_hook_text(text: &str) -> bool {
    static HOOK: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    HOOK.get_or_init(|| {
        regex::Regex::new(r#"\btrs(\.exe)?['"\\]*\s+rewrite\b"#).expect("valid pattern")
    })
    .is_match(text)
}

pub(crate) fn contains_trs_rewrite(val: &Value) -> bool {
    match val {
        Value::String(s) => is_hook_text(s),
        Value::Object(o) => o.values().any(contains_trs_rewrite),
        Value::Array(a) => a.iter().any(contains_trs_rewrite),
        _ => false,
    }
}

/// Drop trs's hooks from one event's list and say where the first one was.
/// An entry that also holds the user's hooks stays, without the trs one.
pub(crate) fn drop_trs(entries: &mut Vec<Value>) -> Option<usize> {
    let mut first = None;
    let mut kept = 0;
    entries.retain_mut(|entry| {
        let mut keep = true;
        if contains_trs_rewrite(entry) {
            first.get_or_insert(kept);
            keep = match entry.get_mut("hooks").and_then(Value::as_array_mut) {
                Some(inner) => {
                    inner.retain(|h| !contains_trs_rewrite(h));
                    !inner.is_empty()
                }
                None => false,
            };
        }
        kept += usize::from(keep);
        keep
    });
    first
}

/// The file at `path` runs trs. A `.json` counts only through its `hooks`: a
/// settings file can name trs in a permission rule and run nothing.
pub(crate) fn has_trs_hook(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    if path.extension().is_none_or(|e| e != "json") {
        return text.contains("trs");
    }
    match serde_json::from_str::<Value>(&text) {
        Ok(v) => v.get("hooks").is_some_and(contains_trs_rewrite),
        Err(_) => is_hook_text(&text),
    }
}

/// Up to 0.12.2 `trs init claude` wrote a file Claude Code never loads. Take
/// the trs entry out of it, and the file too when nothing else is in it.
pub(crate) fn retire(path: &Path, dry_run: bool) -> Result<Option<String>, String> {
    if !has_trs_hook(path) {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut root: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if let Some(events) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        for list in events.values_mut().filter_map(Value::as_array_mut) {
            drop_trs(list);
        }
    }
    let shown = path.display();
    if dry_run {
        return Ok(Some(format!("would remove the unused hook in {shown}")));
    }
    if root.as_object().is_some_and(only_empty_hooks) {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        return Ok(Some(format!("removed {shown} (Claude Code never read it)")));
    }
    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    crate::fs_atomic::write_if_unchanged(path, &text, &format!("{pretty}\n"))
        .map_err(|e| e.to_string())?;
    Ok(Some(format!("removed the unused trs hook from {shown}")))
}

fn only_empty_hooks(root: &Map<String, Value>) -> bool {
    root.iter().all(|(key, v)| {
        key == "hooks"
            && v.as_object()
                .is_some_and(|o| o.values().all(|e| e.as_array().is_some_and(Vec::is_empty)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_users_hook_in_the_same_entry_stays() {
        let mut list = vec![
            json!({"matcher": "Edit", "hooks": [{"command": "fmt"}]}),
            json!({"matcher": "Bash", "hooks": [{"command": "trs rewrite"}, {"command": "guard"}]}),
            json!({"matcher": "Bash", "hooks": [{"command": "/x/trs rewrite"}]}),
            json!({"command": "trs rewrite --caller cursor"}),
        ];
        assert_eq!(drop_trs(&mut list), Some(1));
        assert_eq!(
            list,
            vec![
                json!({"matcher": "Edit", "hooks": [{"command": "fmt"}]}),
                json!({"matcher": "Bash", "hooks": [{"command": "guard"}]}),
            ]
        );
    }

    #[test]
    fn every_installed_form_is_recognized() {
        for cmd in [
            "trs rewrite",
            "/opt/homebrew/bin/trs rewrite --caller codex",
            r"C:\Users\Ana Paz\trs.exe rewrite",
            "'C:/Users/Ana Paz/trs.exe' rewrite",
            "'/a dir/trs' rewrite",
        ] {
            assert!(contains_trs_rewrite(&json!({ "command": cmd })), "{cmd}");
            assert!(
                is_hook_text(&json!({ "command": cmd }).to_string()),
                "{cmd}"
            );
        }
        assert!(!is_hook_text("trs git status"));
        assert!(!is_hook_text("mytrs rewrite"));
    }

    #[test]
    fn a_permission_rule_is_not_a_hook() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        std::fs::write(&p, r#"{"permissions":{"allow":["Bash(trs rewrite:*)"]}}"#).unwrap();
        assert!(!has_trs_hook(&p));
        std::fs::write(
            &p,
            r#"{"hooks":{"PreToolUse":[{"command":"trs rewrite"}]}}"#,
        )
        .unwrap();
        assert!(has_trs_hook(&p));
    }
}
