/// Compact git push/pull/fetch output.
///
/// Strips the remote URL (user already knows the repo), keeps the ref range and branch.
/// Examples:
///   "To https://github.com/user/repo.git\n   ae7dfe3..d6fd77d  main -> main"
///   → "pushed ae7dfe3..d6fd77d main -> main"
///
///   "From https://github.com/user/repo.git\n * branch  main -> FETCH_HEAD\nAlready up to date."
///   → "pulled (up to date)"
///
/// `failed` (non-zero exit) never yields a summary: the output is kept.
pub(crate) fn compact_git_transfer(combined: &str, subcmd: &str, failed: bool) -> String {
    let lines: Vec<&str> = combined
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    if lines.is_empty() {
        return format!("{} (no output)\n", subcmd);
    }

    if failed {
        return failed_transfer(combined);
    }

    // Check for errors
    if let Some(err) = lines
        .iter()
        .find(|l| l.starts_with("fatal:") || l.starts_with("error:"))
    {
        return format!("{}\n", err);
    }

    let verb = match subcmd {
        "push" => "pushed",
        "pull" => "pulled",
        "fetch" => "fetched",
        _ => subcmd,
    };

    let mut parts: Vec<String> = Vec::new();

    for line in &lines {
        // Skip "To/From https://..." lines
        if line.starts_with("To ") || line.starts_with("From ") {
            continue;
        }
        // git's own "nothing to do" lines, matched exactly
        if is_up_to_date(line) {
            return format!("{} (up to date)\n", verb);
        }
        // remote: progress lines — keep only errors, drop counting/compressing/writing
        if line.starts_with("remote:") {
            let after = line["remote:".len()..].trim();
            let is_error = after.starts_with("error:") || after.starts_with("fatal:");
            if !is_error {
                continue;
            }
            parts.push(line.to_string());
            continue;
        }
        // Ref range lines: "ae7dfe3..d6fd77d  main -> main"
        if line.contains("..") && line.contains("->") {
            parts.push(line.to_string());
            continue;
        }
        // New branch/tag: "* [new branch]  feature -> origin/feature"
        if line.contains("[new branch]") || line.contains("[new tag]") {
            let clean = line.trim_start_matches(|c: char| c == '*' || c == ' ');
            parts.push(clean.to_string());
            continue;
        }
        // Fast-forward / merge info
        if line.starts_with("Updating ") || line.starts_with("Fast-forward") {
            parts.push(line.to_string());
            continue;
        }
        // File change summary: "2 files changed, 10 insertions(+), 5 deletions(-)"
        if line.contains("file") && line.contains("changed") {
            parts.push(line.to_string());
            continue;
        }
    }

    if parts.is_empty() {
        format!("{} ok\n", verb)
    } else {
        format!("{} {}\n", verb, parts.join(", "))
    }
}

/// git's exact "nothing to transfer" lines (current and older wording).
fn is_up_to_date(line: &str) -> bool {
    matches!(
        line,
        "Everything up-to-date" | "Already up to date." | "Already up-to-date."
    )
}

/// A failed transfer as it came: the reason can be any line, such as what a
/// pre-push hook printed. Only an output past the passthrough limit is cut.
fn failed_transfer(combined: &str) -> String {
    let max = crate::config::config().limits.passthrough_max_chars;
    let mut out =
        crate::passthrough_cut::cut(combined, max).unwrap_or_else(|| combined.to_string());
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::compact_git_transfer as compact;

    fn compact_git_transfer(input: &str, subcmd: &str) -> String {
        compact(input, subcmd, false)
    }

    #[test]
    fn test_push_normal() {
        let input = "To https://github.com/user/repo.git\n   ae7dfe3..d6fd77d  main -> main\n";
        let result = compact_git_transfer(input, "push");
        assert_eq!(result, "pushed ae7dfe3..d6fd77d  main -> main\n");
        assert!(!result.contains("https://"));
    }

    #[test]
    fn test_push_up_to_date() {
        let input = "Everything up-to-date\n";
        let result = compact_git_transfer(input, "push");
        assert_eq!(result, "pushed (up to date)\n");
    }

    #[test]
    fn test_pull_already_up_to_date() {
        let input = "From https://github.com/user/repo.git\n * branch  main -> FETCH_HEAD\nAlready up to date.\n";
        let result = compact_git_transfer(input, "pull");
        assert_eq!(result, "pulled (up to date)\n");
    }

    #[test]
    fn test_pull_fast_forward() {
        let input = "From https://github.com/user/repo.git\n   ae7dfe3..d6fd77d  main -> origin/main\nUpdating ae7dfe3..d6fd77d\nFast-forward\n 2 files changed, 10 insertions(+), 5 deletions(-)\n";
        let result = compact_git_transfer(input, "pull");
        assert!(result.starts_with("pulled "));
        assert!(result.contains("Updating"));
        assert!(result.contains("2 files changed"));
        assert!(!result.contains("https://"));
    }

    #[test]
    fn test_fetch_new_branch() {
        let input = "From https://github.com/user/repo.git\n * [new branch]      feature -> origin/feature\n";
        let result = compact_git_transfer(input, "fetch");
        assert!(result.starts_with("fetched "));
        assert!(result.contains("[new branch]"));
        assert!(!result.contains("https://"));
    }

    #[test]
    fn test_push_fatal_error() {
        let input = "fatal: unable to access 'https://github.com/user/repo.git/': The requested URL returned error: 403\n";
        let result = compact_git_transfer(input, "push");
        assert!(result.starts_with("fatal:"));
    }

    #[test]
    fn test_push_empty_output() {
        let result = compact_git_transfer("", "push");
        assert_eq!(result, "push (no output)\n");
    }

    #[test]
    fn test_push_remote_progress_stripped() {
        let input = "To https://github.com/user/repo.git\n\
            remote: Enumerating objects: 5, done.\n\
            remote: Counting objects: 100% (5/5), done.\n\
            remote: Compressing objects: 100% (3/3), done.\n\
            remote: Total 3 (delta 1), reused 0 (delta 0), pack-reused 0\n\
               ae7dfe3..d6fd77d  main -> main\n";
        let result = compact_git_transfer(input, "push");
        assert!(result.starts_with("pushed "));
        assert!(!result.contains("remote:"));
        assert!(result.contains("ae7dfe3..d6fd77d"));
    }

    #[test]
    fn test_push_remote_error_preserved() {
        let input = "To https://github.com/user/repo.git\nremote: error: refusing to update checked out branch\n";
        let result = compact_git_transfer(input, "push");
        assert!(result.contains("remote:"));
    }

    #[test]
    fn test_hook_up_to_date_line_is_not_git_up_to_date() {
        let input =
            "lockfile is up to date\nTo github.com:x/y.git\n   abc1234..def5678  main -> main\n";
        let result = compact_git_transfer(input, "push");
        assert!(result.starts_with("pushed "));
        assert!(result.contains("abc1234..def5678"));
    }

    #[test]
    fn test_failed_pull_conflict_is_not_ok() {
        let input = "From github.com:x/y\n * branch main -> FETCH_HEAD\nAuto-merging a.txt\nCONFLICT (content): Merge conflict in a.txt\nAutomatic merge failed; fix conflicts and then commit the result.\n";
        let result = compact(input, "pull", true);
        assert!(result.contains("CONFLICT (content): Merge conflict in a.txt"));
        assert!(result.contains("Automatic merge failed"));
        assert!(!result.contains("pulled"));
    }

    #[test]
    fn test_failed_push_keeps_rejected_line() {
        let input = "To github.com:x/y.git\n ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs to 'github.com:x/y.git'\nhint: Updates were rejected\n";
        let result = compact(input, "push", true);
        assert!(result.contains("! [rejected]"));
        assert!(result.contains("error: failed to push"));
        assert!(result.contains("hint:"));
    }

    #[test]
    fn test_failed_push_keeps_what_the_hook_printed() {
        let input = "src/a.rs:10:5: unused variable\nlockfile is up to date\nerror: failed to push some refs to 'x'\n";
        assert_eq!(compact(input, "push", true), input);
    }

    #[test]
    fn test_long_failed_push_is_cut_but_keeps_errors_and_tail() {
        let noise = "running a step of the hook\n".repeat(20_000);
        let input = format!("{noise}error: unused variable foo\n{noise}error: failed to push\n");
        let result = compact(&input, "push", true);
        assert!(result.len() < input.len() / 10);
        assert!(result.contains("lines omitted"));
        assert!(result.contains("error: unused variable foo"));
        assert!(result.ends_with("error: failed to push\n"));
    }
}
