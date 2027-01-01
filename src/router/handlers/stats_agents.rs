//! `trs stats --by-agent`: the per-agent table and its `--json` form.

use super::common::estimate_tokens;
use super::stats_render::{aggregate, CommandAgg};
use crate::tracker::{format_bytes_human, HistoryEntry};

/// Most tokens saved first; untagged runs are one "(untagged)" row.
pub(crate) fn agent_rows(entries: &[HistoryEntry]) -> Vec<(String, CommandAgg)> {
    aggregate(entries, |e| Some(e.agent_label().to_string()))
}

/// Per-agent breakdown. Aggregates count / tokens saved / avg
/// compression for each distinct `TRS_AGENT` label in the log.
/// Rules-only agents and direct-shell invocations show up as
/// "(untagged)" since no programmatic signal is available there.
pub(crate) fn print_by_agent(entries: &[HistoryEntry]) {
    let rows = agent_rows(entries);
    let total_cmds = entries.len();
    let any_bypass = rows.iter().any(|(_, a)| a.bypass_count > 0);

    println!("trs Token Savings: by agent");
    println!("{}", "=".repeat(60));
    println!("{}", super::stats::period_line(entries));
    println!(
        "  {:<14} {:>6} {:>8}  {:>6}  {:>10}  {:>10}",
        "AGENT", "CALLS", "SHARE", "AVG -%", "SAVED", "BYPASS"
    );
    println!("{}", "\u{2500}".repeat(60));
    for (agent, stats) in &rows {
        let share = if total_cmds > 0 {
            100.0 * stats.count as f64 / total_cmds as f64
        } else {
            0.0
        };
        let bypass_cell = format_bypass_cell(stats.bypass_count, stats.count);
        println!(
            "  {:<14} {:>6} {:>7.1}%  {:>5.0}%  {:>10}  {:>10}",
            agent,
            stats.count,
            share,
            stats.avg_reduction_pct(),
            format_bytes_human(estimate_tokens(stats.saved())),
            bypass_cell,
        );
    }
    println!();
    println!("Labels come from TRS_AGENT, set by the agent's hook or plugin. (untagged) is");
    println!("everything else: rules-only agents (Devin Desktop, Zed, Antigravity), commands");
    println!("typed by hand, scripts, and other tools' test runs. Narrow it with --days N.");
    if any_bypass {
        println!();
        println!("BYPASS counts commands the agent prefixed with TRS_SKIP=1, trs stepped");
        println!("aside and didn't compress. High rates suggest the agent is reaching for");
        println!("the escape hatch on routine commands; consider refreshing prompts.");
    }
    println!();
    println!("More: https://github.com/dPeluChe/trs/blob/main/docs/features/stats.md");
}

/// Render the BYPASS column for one row. Zero is shown as plain "0"
/// (no parens) so the eye skips over it; non-zero shows the count and
/// rate, which is what the user is actually looking for.
fn format_bypass_cell(bypass_count: usize, total_count: usize) -> String {
    if bypass_count == 0 {
        "0".to_string()
    } else if total_count == 0 {
        format!("{}", bypass_count)
    } else {
        let pct = 100.0 * bypass_count as f64 / total_count as f64;
        format!("{} ({:.1}%)", bypass_count, pct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bypass_cell_zero_is_plain() {
        // Eye-skip rendering for the common case.
        assert_eq!(format_bypass_cell(0, 100), "0");
        assert_eq!(format_bypass_cell(0, 0), "0");
    }

    #[test]
    fn format_bypass_cell_includes_rate_when_nonzero() {
        // Non-zero shows count and rate so the user can tell at a
        // glance whether bypass is rare or chronic.
        assert_eq!(format_bypass_cell(3, 142), "3 (2.1%)");
        assert_eq!(format_bypass_cell(50, 100), "50 (50.0%)");
    }

    #[test]
    fn format_bypass_cell_zero_total_omits_rate() {
        // Defensive: avoid div-by-zero when total is 0 but bypass > 0
        // (shouldn't happen in practice — bypass entries also count
        // as commands — but the guard keeps the function total).
        assert_eq!(format_bypass_cell(2, 0), "2");
    }
}
