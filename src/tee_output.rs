//! The raw output of a run, saved where a cut summary can point to it.

/// Save full command output to ~/.trs/tee/ for failure recovery.
/// Returns the path to the saved file, or None if saving failed.
pub(crate) fn save_tee_output(cmd: &str, stdout: &str, stderr: &str) -> Option<String> {
    let tee_dir = crate::tracker::trs_dir()?.join("tee");

    // Create tee directory if needed
    std::fs::create_dir_all(&tee_dir).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tee_dir, std::fs::Permissions::from_mode(0o700));
    }

    // Clean old tee files (keep last N from config)
    let max_files = crate::config::config().limits.tee_max_files;
    if let Ok(entries) = std::fs::read_dir(&tee_dir) {
        let mut files: Vec<std::path::PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().map_or(false, |e| e == "log"))
            .collect();
        files.sort();
        if files.len() > max_files {
            for old in &files[..files.len() - max_files] {
                let _ = std::fs::remove_file(old);
            }
        }
    }

    // The pid keeps two sessions that run the same command in the same second apart.
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let safe_cmd = crate::redact::redact_secrets(cmd)
        .chars()
        .take(40)
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let filename = format!("{}_{}_{}.log", timestamp, std::process::id(), safe_cmd);
    let filepath = tee_dir.join(&filename);

    // Write stdout + stderr
    let mut content = String::new();
    if !stdout.is_empty() {
        content.push_str(stdout);
    }
    if !stderr.is_empty() {
        if !content.is_empty() {
            content.push_str("\n--- stderr ---\n");
        }
        content.push_str(stderr);
    }

    // Truncate if exceeds max size, keeping the head and the tail.
    let max_bytes = crate::config::config().limits.tee_max_bytes;
    let content = truncate_middle(content, max_bytes);

    // mode 0600: tee/*.log can carry response bodies that include
    // credentials or session tokens — user-only readable on Unix.
    write_user_only(&filepath, content.as_bytes()).ok()?;
    crate::pointer_recall::note_pointer();
    Some(filepath.to_string_lossy().to_string())
}

/// Cut `content` to about `max_bytes` by dropping the middle, keeping the
/// start and the end (errors usually sit at the end). Cuts land on char
/// boundaries, so multibyte text never panics. 0 means no limit.
fn truncate_middle(content: String, max_bytes: usize) -> String {
    if max_bytes == 0 || content.len() <= max_bytes {
        return content;
    }
    let mut head_end = max_bytes / 2;
    while !content.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = content.len() - (max_bytes - max_bytes / 2);
    while !content.is_char_boundary(tail_start) {
        tail_start += 1;
    }
    format!(
        "{}\n--- {} bytes omitted from the middle (limit {} bytes) ---\n{}",
        &content[..head_end],
        tail_start - head_end,
        max_bytes,
        &content[tail_start..]
    )
}

fn write_user_only(path: &std::path::Path, content: &[u8]) -> std::io::Result<()> {
    use std::fs::OpenOptions;
    use std::io::Write;
    let mut opts = OpenOptions::new();
    opts.create(true).truncate(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(content)
}

#[cfg(test)]
mod tests {
    use super::truncate_middle;

    #[test]
    fn a_secret_in_the_command_is_not_in_the_file_name() {
        let path = super::save_tee_output("mysql --password=hunter2 admin", "out", "").unwrap();
        assert!(
            !path.contains("hunter2") && path.contains("admin"),
            "{path}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn under_limit_is_unchanged() {
        assert_eq!(truncate_middle("hello".into(), 100), "hello");
        assert_eq!(truncate_middle("hello".into(), 0), "hello");
    }

    #[test]
    fn keeps_head_and_tail_with_marker() {
        let content = format!("HEAD{}TAIL", "x".repeat(1000));
        let out = truncate_middle(content, 100);
        assert!(out.starts_with("HEAD"));
        assert!(out.ends_with("TAIL"));
        assert!(out.contains("bytes omitted from the middle"));
        assert!(out.contains("\n--- 908 bytes omitted"));
    }

    #[test]
    fn multibyte_boundaries_do_not_panic() {
        let content = "ñ".repeat(5000);
        for max in 1..40 {
            let out = truncate_middle(content.clone(), max);
            assert!(out.contains("omitted"));
        }
        let out = truncate_middle("日本語".repeat(100), 31);
        assert!(out.contains("omitted"));
    }
}
