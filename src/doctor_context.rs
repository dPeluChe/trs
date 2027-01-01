//! `trs doctor --context`: the MCP servers and skills a Claude Code session
//! carries, which were never used, and what long pauses cost.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::context_load::{newest_session, read, server_key, SessionLoad};
use crate::context_usage::{scan, Usage};
use crate::doctor::Check;
use crate::exec_verdict::{exit_with_error, format_of};

const NAMES_SHOWN: usize = 12;

struct Report {
    days: u64,
    load: SessionLoad,
    usage: Usage,
}

pub(crate) fn claude_dir() -> Option<PathBuf> {
    let home = crate::init::home_dir().ok()?;
    Some(crate::agent_home::path(&home, ".claude"))
}

/// The line in plain `trs doctor`: reads one transcript, so it stays fast.
/// Counts only: this text goes into `trs report bug`.
pub(crate) fn check() -> Option<Check> {
    let session = newest_session(&claude_dir()?, &std::env::current_dir().ok()?)?;
    let load = read(&session)?;
    let detail = format!(
        "Claude Code carries {} and {} here, ~{} tokens",
        count(load.servers.len(), "MCP server"),
        count(load.skills.len(), "skill"),
        human_k(tokens(&load))
    );
    Some(
        Check::pass("session context", detail)
            .with_hint("run `trs doctor --context` to see which ones you never use"),
    )
}

pub(crate) fn run(days: u64, json: bool) {
    let fail = |message: &str| exit_with_error(format_of(json), message, 1);
    let Some(claude) = claude_dir() else {
        fail("trs: no home folder")
    };
    let Ok(cwd) = std::env::current_dir() else {
        fail("trs: the current folder does not exist")
    };
    let Some(load) = newest_session(&claude, &cwd).and_then(|s| read(&s)) else {
        fail("trs: no Claude Code session found for this folder; run it where you use Claude Code")
    };
    let since = SystemTime::now()
        .checked_sub(Duration::from_secs(days.saturating_mul(86_400)))
        .unwrap_or(UNIX_EPOCH);
    let mut usage = scan(&claude, since);
    if let Some(file) = crate::rewrite_permissions::claude_json_path() {
        usage.skills.extend(skills_typed(&file, since));
    }
    let report = Report { days, load, usage };
    if json {
        println!("{}", report.json());
    } else {
        print!("{}", report.text());
    }
}

/// `/name` typed by the user never shows as a call in the transcript; Claude Code dates it here.
fn skills_typed(claude_json: &Path, since: SystemTime) -> HashSet<String> {
    let since = since
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let state = std::fs::read(claude_json)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or_default();
    state["skillUsage"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| v["lastUsedAt"].as_u64().is_some_and(|t| t >= since))
        .map(|(name, _)| name.clone())
        .collect()
}

impl Report {
    fn calls(&self, server: &str) -> usize {
        let calls = self.usage.mcp_calls.get(&server_key(server));
        calls.copied().unwrap_or(0)
    }

    /// `plugin:skill` and `skill` are the same one: Claude Code records either.
    fn unused_skills(&self) -> Vec<&(String, usize)> {
        let bare = |n: &str| n.rsplit(':').next().unwrap_or(n).to_string();
        let used: HashSet<String> = self.usage.skills.iter().map(|n| bare(n)).collect();
        let mut unused: Vec<_> = self
            .load
            .skills
            .iter()
            .filter(|(n, _)| !used.contains(&bare(n)))
            .collect();
        unused.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        unused
    }

    fn text(&self) -> String {
        let (load, days) = (&self.load, self.days);
        let mut out = format!(
            "\n  What Claude Code carries in this project\n\n  \
             MCP servers and skills: ~{} tokens, read again with every request.\n",
            human_k(tokens(load))
        );
        if load.servers.is_empty() {
            out.push_str("\n  MCP servers: none\n");
        } else {
            let width = load
                .servers
                .iter()
                .map(|s| s.name.chars().count())
                .max()
                .unwrap_or(0)
                .max(11);
            out.push_str(&format!(
                "\n  {:<width$}  {:>5}  {:>7}  calls in {days} days, all projects\n",
                "MCP servers", "tools", "tokens"
            ));
            for s in &load.servers {
                let calls = match self.calls(&s.name) {
                    0 => "none".to_string(),
                    n => n.to_string(),
                };
                out.push_str(&format!(
                    "  {:<width$}  {:>5}  {:>7}  {calls}\n",
                    s.name,
                    s.tools,
                    format!("~{}", human_k(s.tokens))
                ));
            }
        }
        out.push_str(&self.skills_text());
        if self.usage.resumes > 0 {
            out.push_str(&format!(
                "\n  Long pauses: {} a session went on after more than an hour, and its whole\n  \
                 context was written again: ~{:.1}% of the cost of {days} days.\n  \
                 \u{2192} compact or start a new session before you leave a big one\n",
                count(self.usage.resumes, "time"),
                self.usage.resume_share * 100.0
            ));
        }
        out.push('\n');
        out
    }

    fn skills_text(&self) -> String {
        let sum = |tokens: &mut dyn Iterator<Item = usize>| human_k(tokens.sum());
        let skills = &self.load.skills;
        let mut out = format!(
            "\n  Skills: {} listed, ~{} tokens\n",
            skills.len(),
            sum(&mut skills.iter().map(|s| s.1))
        );
        let unused = self.unused_skills();
        if !unused.is_empty() {
            let mut names: Vec<&str> = unused
                .iter()
                .take(NAMES_SHOWN)
                .map(|s| s.0.as_str())
                .collect();
            let more = format!("and {} more (--json lists all)", unused.len() - names.len());
            if unused.len() > names.len() {
                names.push(&more);
            }
            out.push_str(&format!(
                "  Not used in {} days: {}, ~{} tokens. Biggest first:\n    {}\n",
                self.days,
                unused.len(),
                sum(&mut unused.iter().map(|s| s.1)),
                names.join(", ")
            ));
        }
        if unused.is_empty() && self.load.servers.iter().all(|s| self.calls(&s.name) > 0) {
            return out;
        }
        out.push_str(
            "\n  \u{2192} in Claude Code, `/mcp` turns a server off for this project and keeps its setup;\n    \
             `/skills` hides a skill, and `/skill-doctor` shows the cost of each one\n",
        );
        out
    }

    fn json(&self) -> Value {
        let servers: Vec<Value> = self
            .load
            .servers
            .iter()
            .map(|s| {
                serde_json::json!({
                    "name": s.name, "tools": s.tools, "tokens_est": s.tokens, "calls": self.calls(&s.name),
                })
            })
            .collect();
        let unused: Vec<Value> = self
            .unused_skills()
            .iter()
            .map(|(name, tokens)| serde_json::json!({"name": name, "tokens_est": tokens}))
            .collect();
        serde_json::json!({
            "days": self.days,
            "transcripts_read": self.usage.sessions,
            "tokens_est": tokens(&self.load),
            "mcp_servers": servers,
            "skills": {
                "listed": self.load.skills.len(),
                "tokens_est": self.load.skills.iter().map(|s| s.1).sum::<usize>(),
                "unused": unused,
            },
            "long_pauses": {
                "count": self.usage.resumes,
                "cost_share_est": (self.usage.resume_share * 1000.0).round() / 1000.0,
            },
        })
    }
}

fn tokens(load: &SessionLoad) -> usize {
    let servers: usize = load.servers.iter().map(|s| s.tokens).sum();
    servers + load.skills.iter().map(|s| s.1).sum::<usize>()
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn human_k(n: usize) -> String {
    crate::doctor_checks::human_k(n)
}

#[cfg(test)]
#[path = "doctor_context_tests.rs"]
mod tests;
