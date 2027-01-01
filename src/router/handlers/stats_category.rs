//! `trs stats --by-category`: what the commands were for, alone or per agent.

use super::common::estimate_tokens;
use super::stats_render::{aggregate, print_view_json, CommandAgg};
use crate::command_category;
use crate::tracker::{format_bytes_human, HistoryEntry};

type AgentCategory = (String, &'static str);

/// Most used first: this view is about behaviour, not about savings.
fn category_rows(entries: &[HistoryEntry]) -> Vec<(&'static str, CommandAgg)> {
    let mut rows = aggregate(entries, |e| Some(command_category::of(&e.cmd)));
    rows.sort_by_key(|(_, a)| std::cmp::Reverse(a.count));
    rows
}

fn agent_category_rows(entries: &[HistoryEntry]) -> Vec<(AgentCategory, CommandAgg)> {
    let mut rows = aggregate(entries, |e| {
        Some((e.agent_label().to_string(), command_category::of(&e.cmd)))
    });
    rows.sort_by(|((a, _), x), ((b, _), y)| a.cmp(b).then(y.count.cmp(&x.count)));
    rows
}

pub(crate) fn print_by_category_json(entries: &[HistoryEntry], by_agent: bool) {
    if !by_agent {
        let list = category_rows(entries)
            .iter()
            .map(|(k, a)| a.json("category", k))
            .collect();
        return print_view_json(entries, "by_category", list);
    }
    let list = agent_category_rows(entries)
        .iter()
        .map(|((agent, category), a)| {
            let mut row = a.json("category", category);
            row["agent"] = agent.as_str().into();
            row
        })
        .collect();
    print_view_json(entries, "by_agent_category", list);
}

pub(crate) fn print_by_category(entries: &[HistoryEntry]) {
    println!("trs commands by category");
    println!("{}", "=".repeat(50));
    println!("{}", super::stats::period_line(entries));
    println!(
        "  {:<10} {:>7} {:>8}  {:>6}  {:>10}",
        "CATEGORY", "CALLS", "SHARE", "AVG -%", "SAVED"
    );
    println!("{}", "\u{2500}".repeat(50));
    for (category, stats) in category_rows(entries) {
        println!(
            "  {:<10} {:>7} {:>7.1}%  {:>5.0}%  {:>10}",
            category,
            stats.count,
            share(stats.count, entries.len()),
            stats.avg_reduction_pct(),
            format_bytes_human(estimate_tokens(stats.saved())),
        );
    }
    print_footer();
}

/// One row per agent, each cell the share of that agent's own calls.
pub(crate) fn print_by_agent_category(entries: &[HistoryEntry]) {
    let rows = agent_category_rows(entries);
    let mut agents: Vec<(&str, usize)> = Vec::new();
    for ((agent, _), stats) in &rows {
        match agents.last_mut().filter(|(name, _)| name == agent) {
            Some((_, calls)) => *calls += stats.count,
            None => agents.push((agent, stats.count)),
        }
    }
    agents.sort_by_key(|(_, calls)| std::cmp::Reverse(*calls));

    println!("trs commands by agent and category (% of each agent's calls)");
    println!("{}", "=".repeat(95));
    println!("{}", super::stats::period_line(entries));
    print!("  {:<14} {:>7}", "AGENT", "CALLS");
    for category in command_category::all() {
        print!(" {:>7}", category.to_uppercase());
    }
    println!("\n{}", "\u{2500}".repeat(95));
    for (agent, calls) in agents {
        print!("  {agent:<14} {calls:>7}");
        for category in command_category::all() {
            let count = rows
                .iter()
                .find(|((a, c), _)| a == agent && *c == category)
                .map_or(0, |(_, stats)| stats.count);
            match count {
                0 => print!(" {:>7}", "-"),
                _ => print!(" {:>6.1}%", share(count, calls)),
            }
        }
        println!();
    }
    println!();
    println!("trs does not see the same commands from every agent (Claude Code's grep, find");
    println!("and rg run without it), so a gap between two can be the hook, not a habit.");
    print_footer();
}

fn share(count: usize, total: usize) -> f64 {
    100.0 * count as f64 / total.max(1) as f64
}

fn print_footer() {
    println!();
    println!("Commands that ran through trs, plus the file reads its hook notes. An agent's own Read, Edit and Write");
    println!("tools are not commands, so read and write are lower bounds.");
    println!();
    println!("More: https://github.com/dPeluChe/trs/blob/main/docs/features/stats.md");
}
