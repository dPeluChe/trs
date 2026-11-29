//! `trs stats --by-agent`: the per-agent table and its `--json` form.

use super::stats_render::CommandAgg;
use crate::tracker::{format_bytes_human, HistoryEntry};
use std::collections::BTreeMap;

/// Most tokens saved first; untagged runs are one "(untagged)" row.
fn agent_rows(entries: &[HistoryEntry]) -> Vec<(String, CommandAgg)> {
    let mut agg: BTreeMap<String, CommandAgg> = BTreeMap::new();
    for entry in entries {
        let key = entry.agent.as_deref().unwrap_or("(untagged)").to_string();
        let e = agg.entry(key).or_default();
        e.count += 1;
        e.in_bytes += entry.in_bytes;
        e.out_bytes += entry.out_bytes;
        if entry.bypass.unwrap_or(false) {
            e.bypass_count += 1;
        }
    }
    let mut rows: Vec<(String, CommandAgg)> = agg.into_iter().collect();
    rows.sort_by_key(|(_, a)| std::cmp::Reverse(a.saved()));
    rows
}

pub(crate) fn agents_json(entries: &[HistoryEntry]) -> serde_json::Value {
    agent_rows(entries)
        .iter()
        .map(|(agent, s)| {
            serde_json::json!({
                "agent": agent,
                "count": s.count,
                "input_bytes": s.in_bytes,
                "output_bytes": s.out_bytes,
                "saved_bytes": s.saved(),
                "saved_tokens": s.saved() / 4,
                "avg_reduction_pct": (s.avg_reduction_pct() * 10.0).round() / 10.0,
                "bypass_count": s.bypass_count,
            })
        })
        .collect()
}

/// Per-agent breakdown. Aggregates count / tokens saved / avg
/// compression for each distinct `TRS_AGENT` label in the log.
/// Rules-only agents and direct-shell invocations show up as
/// "(untagged)" since no programmatic signal is available there.
pub(crate) fn print_by_agent(entries: &[HistoryEntry]) {
    let rows = agent_rows(entries);
    let total_cmds: usize = rows.iter().map(|(_, a)| a.count).sum();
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
            format_bytes_human(stats.saved() / 4),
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
pub(crate) fn format_bypass_cell(bypass_count: usize, total_count: usize) -> String {
    if bypass_count == 0 {
        "0".to_string()
    } else if total_count == 0 {
        format!("{}", bypass_count)
    } else {
        let pct = 100.0 * bypass_count as f64 / total_count as f64;
        format!("{} ({:.1}%)", bypass_count, pct)
    }
}
