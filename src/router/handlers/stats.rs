//! Stats command handler.
//!
//! Displays token savings statistics from the execution history.

use time::OffsetDateTime;

use crate::tracker;

/// Month abbreviations for timestamp formatting.
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Resolve the local timezone offset (cached for the process lifetime).
pub(crate) fn local_offset() -> time::UtcOffset {
    time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC)
}

/// Format a Unix timestamp as YYYY-MM-DD in local time.
/// "Mon Apr 20" style label for today's date in the user's local
/// timezone. Used in the `--history` header so the agent can see the
/// current day of week and calendar date without shelling out to
/// `date`.
pub(crate) fn today_date_label(offset: time::UtcOffset) -> String {
    let now = OffsetDateTime::now_utc().to_offset(offset);
    format!("{:?} {:?} {}", now.weekday(), now.month(), now.day())
}

pub(crate) fn format_date(ts: u64) -> String {
    let offset = local_offset();
    match OffsetDateTime::from_unix_timestamp(ts as i64) {
        Ok(dt) => {
            let local = dt.to_offset(offset);
            format!(
                "{:04}-{:02}-{:02}",
                local.year(),
                local.month() as u8,
                local.day()
            )
        }
        Err(_) => "—".to_string(),
    }
}

/// Format a Unix timestamp (seconds) into "Mar 27 14:32" local-time string.
/// "Period: first → last (N days)" over the entries shown, so a table never
/// hides whether it covers a week or the whole history.
pub(crate) fn period_line(entries: &[crate::tracker::HistoryEntry]) -> String {
    let first = entries.iter().map(|e| e.ts).min().unwrap_or(0);
    let last = entries.iter().map(|e| e.ts).max().unwrap_or(0);
    let days = ((last.saturating_sub(first) as f64 / 86400.0).ceil() as u64).max(1);
    let offset = local_offset();
    format!(
        "Period: {} → {} ({} day{})",
        format_timestamp(first, offset),
        format_timestamp(last, offset),
        days,
        if days == 1 { "" } else { "s" }
    )
}

pub(crate) fn format_timestamp(ts: u64, offset: time::UtcOffset) -> String {
    let dt = OffsetDateTime::from_unix_timestamp(ts as i64).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let local = dt.to_offset(offset);
    let month = MONTHS[local.month() as usize - 1];
    format!(
        "{} {:>2} {:02}:{:02}",
        month,
        local.day(),
        local.hour(),
        local.minute(),
    )
}

/// Input for the stats command.
#[derive(Debug, Clone)]
pub struct StatsInput {
    /// Show recent command history.
    pub history: bool,
    /// Filter to current project only.
    pub project: bool,
    /// Output as JSON.
    pub json: bool,
    /// Break down totals by AI agent (from `TRS_AGENT` attribution).
    pub by_agent: bool,
    /// Group by what the command is for; with `by_agent`, one row per agent.
    pub by_category: bool,
    /// The files agents open, instead of the savings.
    pub reads: bool,
    /// Aggregate by normalised command family (strips paths/flags).
    pub by_command: bool,
    /// Coverage analysis: which commands are passing through with poor
    /// compression vs which have effective parsers.
    pub coverage: bool,
    pub days: Option<u64>,
    /// Row cap. Overrides the default for either `--history` (20) or
    /// the summary's Top Commands table (15).
    pub limit: Option<usize>,
}

/// Default row cap for `--history`.
const DEFAULT_HISTORY_LIMIT: usize = 20;
/// Default row cap for the summary's Top Commands table.
const DEFAULT_TOP_LIMIT: usize = 15;

/// Execute the stats command and print results to stdout.
pub fn handle_stats(input: &StatsInput) {
    if input.reads {
        return print_reads(input.days, input.project, input.limit, input.json);
    }
    let entries = if input.project {
        tracker::read_project_history()
    } else {
        tracker::read_history()
    };

    // `--days` scopes every view. The summary keeps lifetime by default on
    // purpose: "tokens saved" is a cumulative total and the honest answer to
    // "was trs worth installing" — unlike the efficiency percentage, it does
    // not get distorted by an old outlier, it just grows.
    let entries: Vec<tracker::HistoryEntry> = match input.days {
        Some(d) => {
            let cutoff = tracker::seconds_ago(d);
            entries.into_iter().filter(|e| e.ts >= cutoff).collect()
        }
        None => entries,
    };

    // `--history` lists every run; every other view shares one filtered set.
    let all = entries.len();
    let project = input
        .project
        .then(|| std::env::current_dir().unwrap_or_default());
    let since = input.days.map_or(0, tracker::seconds_ago);
    let noted = crate::read_log::entries(since, project.as_deref());
    let (pointers, reads) = if input.history {
        (0, 0)
    } else {
        crate::pointer_recall::recall(&entries, &noted)
    };
    let reruns = (!input.history && !input.json).then(|| crate::rerun_rate::analyze(&entries));
    let mut entries = entries;
    if input.by_category {
        entries.retain(|e| e.is_measured());
        entries.extend(noted.into_iter().map(|r| r.into_history()));
    } else if !input.history {
        entries.retain(|e| e.counts_toward_totals());
    }
    let left_out = all.saturating_sub(entries.len());

    if input.coverage {
        let limit = input.limit.unwrap_or(15);
        super::stats_coverage::print_coverage(
            &entries,
            limit,
            input.json,
            input.days.unwrap_or(30),
        );
        return;
    }

    if input.json {
        let history_limit = input.limit.unwrap_or(DEFAULT_HISTORY_LIMIT);
        let top_limit = input.limit.unwrap_or(DEFAULT_TOP_LIMIT);
        if input.by_category {
            print_by_category_json(&entries, input.by_agent);
        } else if input.by_agent {
            print_rows_json(&entries, "by_agent", "agent", &agent_rows(&entries));
        } else if input.by_command {
            let rows = command_rows(&entries, input.limit.unwrap_or(usize::MAX));
            print_rows_json(&entries, "by_command", "command", &rows);
        } else {
            print_json(&entries, input.history, history_limit, top_limit);
        }
        return;
    }

    if entries.is_empty() {
        println!("No history yet. Run some commands through trs to start tracking.");
        return;
    }

    if input.by_category {
        match input.by_agent {
            true => print_by_agent_category(&entries),
            false => print_by_category(&entries),
        }
        return;
    }

    if input.by_agent {
        print_by_agent(&entries);
        return;
    }

    if input.by_command {
        let limit = input.limit.unwrap_or(DEFAULT_TOP_LIMIT);
        print_by_command(&entries, limit);
        return;
    }

    if input.history {
        let limit = input.limit.unwrap_or(DEFAULT_HISTORY_LIMIT);
        print_history(&entries, limit);
    } else {
        let top_limit = input.limit.unwrap_or(DEFAULT_TOP_LIMIT);
        print_summary(&entries, top_limit, input.days);
        print_section(input.days, input.project);
    }
    if left_out > 0 && !input.history {
        println!(
            "\n{left_out} runs left out of the totals (failed, over {} KB raw, or a file read trs left as it was).",
            tracker::HistoryEntry::TOTALS_MAX_BYTES / 1000
        );
    }
    if pointers > 0 {
        println!(
            "\nSaved-output pointers: {}; read back by a shell command: {} (reads through an agent's own file tool are not seen).",
            pointers, reads
        );
    }
    if let Some(r) = &reruns {
        crate::rerun_rate::print(r);
    }
}

/// Normalise a full command string to its "family" key:
/// strips file paths, numeric IDs, and flags — keeps only the
/// binary name plus up to two meaningful subcommand tokens.
///
/// Examples:
///   "grep -rn foo /src"          → "grep"
///   "git diff --stat origin/main" → "git diff"
///   "npm run format:check"        → "npm run format:check"
///   "gh pr view 123"              → "gh pr view"
///   "cargo test --lib"            → "cargo test"
pub(crate) fn normalize_cmd(cmd: &str) -> String {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    let base = match parts.first() {
        Some(b) => *b,
        None => return String::new(),
    };

    // Helper: is a token a "meaningful" subcommand (not a flag, path, or number)?
    let is_subcmd = |t: &str| -> bool {
        !t.starts_with('-')
            && !t.starts_with('/')
            && !t.starts_with('~')
            && !t.starts_with('.')
            && !t
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
    };

    match base {
        // Commands where binary + subcommand matters
        "git" | "cargo" | "docker" | "kubectl" | "helm" | "terraform" | "aws" => {
            match parts.get(1).copied().filter(|t| is_subcmd(t)) {
                Some(sub) => format!("{} {}", base, sub),
                None => base.to_string(),
            }
        }
        // gh has 3-token commands: gh pr view, gh run list
        "gh" => {
            let sub1 = parts.get(1).copied().filter(|t| is_subcmd(t));
            let sub2 = parts.get(2).copied().filter(|t| is_subcmd(t));
            match (sub1, sub2) {
                (Some(s1), Some(s2)) => format!("{} {} {}", base, s1, s2),
                (Some(s1), None) => format!("{} {}", base, s1),
                _ => base.to_string(),
            }
        }
        // npm/pnpm/bun/yarn run <script> — include script name
        "npm" | "pnpm" | "bun" | "yarn" => {
            let sub = parts.get(1).copied().unwrap_or("");
            if sub == "run" {
                let script = parts.get(2).copied().filter(|t| is_subcmd(t));
                match script {
                    Some(s) => format!("{} run {}", base, s),
                    None => format!("{} run", base),
                }
            } else if is_subcmd(sub) {
                format!("{} {}", base, sub)
            } else {
                base.to_string()
            }
        }
        // Everything else: binary name only
        _ => base.to_string(),
    }
}

use super::stats_agents::{agent_rows, print_by_agent};
use super::stats_category::{print_by_agent_category, print_by_category, print_by_category_json};
use super::stats_reads::{print_reads, print_section};
use super::stats_render::{
    command_rows, print_by_command, print_history, print_json, print_rows_json, print_summary,
};
