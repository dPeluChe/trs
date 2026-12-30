use std::collections::BTreeMap;

use super::super::common::{CommandContext, CommandResult, CommandStats};
use super::ParseHandler;
use crate::OutputFormat;

/// Branches-per-prefix threshold above which we collapse to `prefix/* (+N more)`.
/// 3 is the smallest count where listing is clearly worse than a summary.
const COLLAPSE_THRESHOLD: usize = 3;

/// Names listed inside one `prefix/{a, b, c}` group before "+N more". The
/// braces already save the repeated prefix without losing a name; the cap is
/// only for repos with hundreds of branches. At 2, `git branch -a` hid 33 of
/// 36 remote branches from an agent looking for one.
const NAMES_SHOWN_PER_GROUP: usize = 50;

impl ParseHandler {
    pub(crate) fn handle_git_branch(
        file: &Option<std::path::PathBuf>,
        ctx: &CommandContext,
    ) -> CommandResult {
        let input = Self::read_input(file)?;
        let input_bytes = input.len();
        let mut current = String::new();
        let mut local: Vec<String> = Vec::new();
        let mut remote: Vec<String> = Vec::new();

        for line in input.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.contains("->") {
                continue;
            }
            let is_current = trimmed.starts_with('*');
            let name = trimmed.trim_start_matches("* ").trim().to_string();
            if is_current {
                current = name.clone();
            }
            if name.starts_with("remotes/") || name.starts_with("origin/") {
                remote.push(name.trim_start_matches("remotes/").to_string());
            } else {
                local.push(name);
            }
        }

        let output = match ctx.format {
            OutputFormat::Json => serde_json::json!({
                "current": current,
                "local": local,
                "remote": remote,
                "local_count": local.len(),
                "remote_count": remote.len(),
            })
            .to_string(),
            _ => render_compact(&current, &local, &remote),
        };
        crate::parse_out::emit(&output);
        if ctx.stats {
            CommandStats::new()
                .with_reducer("git-branch")
                .with_input_bytes(input_bytes)
                .with_output_bytes(output.len())
                .print();
        }
        Ok(())
    }
}

/// Render a compact text view by grouping branches under their common prefix
/// and collapsing groups larger than `COLLAPSE_THRESHOLD`. Remote branches
/// that only shadow a local are named in one line at the end.
fn render_compact(current: &str, local: &[String], remote: &[String]) -> String {
    let mut out = String::new();

    // Past the remote's name, the rest is the branch: `origin/fix/x` shadows
    // `fix/x`, and says nothing about a local `x`.
    let remote_unique: Vec<&String> = remote
        .iter()
        .filter(|r| {
            let short = r.split_once('/').map_or(r.as_str(), |(_, rest)| rest);
            !local.iter().any(|l| l == short)
        })
        .collect();

    // `git branch -r` has no current branch.
    if !current.is_empty() {
        out.push_str(&format!("* {}\n", current));
    }

    let other_local: Vec<&String> = local.iter().filter(|b| *b != current).collect();
    if !other_local.is_empty() {
        render_group(&mut out, &other_local, "");
    }
    if !remote_unique.is_empty() {
        render_group(&mut out, &remote_unique, "");
    }
    out.push_str(&shadowed_line(local, remote));
    out
}

/// The remote branches left out above because a local one has the name.
fn shadowed_line(local: &[String], remote: &[String]) -> String {
    let on_remote: Vec<(&str, &str)> = remote
        .iter()
        .filter_map(|r| r.split_once('/'))
        .filter(|(_, short)| local.iter().any(|l| l == short))
        .collect();
    let Some((name, _)) = on_remote.first() else {
        return String::new();
    };
    if on_remote.iter().any(|(r, _)| r != name) {
        return format!("  +{} on remotes, same names\n", on_remote.len());
    }
    if on_remote.len() == local.len() && local.len() > 1 {
        return format!("  also on {name}: all\n");
    }
    if on_remote.len() > NAMES_SHOWN_PER_GROUP {
        return format!("  also on {name}: {} of them\n", on_remote.len());
    }
    let names: Vec<&str> = on_remote.iter().map(|(_, short)| *short).collect();
    format!("  also on {name}: {}\n", names.join(", "))
}

/// `chore/a, chore/b, chore/c` as `chore/{a, b, c}`: same names, one prefix.
fn nest_tails(tails: &[&str]) -> Vec<String> {
    let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut out: Vec<String> = Vec::new();
    for tail in tails {
        match tail.split_once('/') {
            Some((head, rest)) => groups.entry(head).or_default().push(rest),
            None => out.push(tail.to_string()),
        }
    }
    for (head, rests) in groups {
        if rests.len() < COLLAPSE_THRESHOLD {
            out.extend(rests.iter().map(|r| format!("{head}/{r}")));
        } else {
            out.push(format!("{head}/{{{}}}", nest_tails(&rests).join(", ")));
        }
    }
    out
}

/// Group a flat branch list by its first path segment and emit either the
/// full names (for small groups) or a `prefix/* (k/N)` summary (for large ones).
fn render_group(out: &mut String, branches: &[&String], indent: &str) {
    let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut bare: Vec<&str> = Vec::new(); // no slash → can't group
    for b in branches {
        match b.split_once('/') {
            Some((prefix, rest)) => groups.entry(prefix.to_string()).or_default().push(rest),
            None => bare.push(b.as_str()),
        }
    }

    // Emit bare names first — they're usually main branches worth surfacing.
    for name in &bare {
        out.push_str(&format!("{}  {}\n", indent, name));
    }

    for (prefix, children) in &groups {
        if children.len() < COLLAPSE_THRESHOLD {
            for c in children {
                out.push_str(&format!("{}  {}/{}\n", indent, prefix, c));
            }
            continue;
        }
        // Collapse: show first NAMES_SHOWN_PER_GROUP tails + count of the rest.
        let shown = &children[..children.len().min(NAMES_SHOWN_PER_GROUP)];
        let hidden = children.len() - shown.len();
        let mut more = String::new();
        if hidden > 0 {
            crate::parse_out::mark_dropped();
            more = format!(" (+{} more)", hidden);
        }
        out.push_str(&format!(
            "{}  {}/{{{}}}{}\n",
            indent,
            prefix,
            nest_tails(shown).join(", "),
            more,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_remote_is_a_shadow_only_of_the_same_branch() {
        let out = render_compact(
            "fix/x",
            &names(&["fix/x", "y"]),
            &names(&["origin/fix/x", "origin/fix/y"]),
        );
        assert!(!out.contains("origin/fix/x"), "{out}");
        assert!(out.contains("origin/fix/y"), "{out}");
    }

    #[test]
    fn shared_prefixes_nest_with_every_name_kept() {
        let remote = names(&[
            "origin/chore/a",
            "origin/chore/b",
            "origin/chore/c",
            "origin/docs/d",
            "origin/e",
        ]);
        let out = render_compact("main", &names(&["main"]), &remote);
        assert!(out.contains("origin/{e, chore/{a, b, c}, docs/d}"), "{out}");
        assert!(!out.contains("more"), "{out}");
    }
}
