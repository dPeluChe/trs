//! `trs rewrite` — Hook command rewriter for AI coding tools.
//!
//! Called by PreToolUse/BeforeTool hooks. Reads the command from stdin,
//! decides if it should go through trs, and outputs the rewritten command.
//!
//! Protocol (Claude Code / Gemini CLI):
//!   stdin:  {"tool_name":"Bash","tool_input":{"command":"git status"}}
//!   stdout: (empty = no change, or modified JSON)
//!   exit 0 = allow
//!
//! Decision logic (which commands get wrapped) lives in `rewrite_decide.rs`.
//! This module owns the I/O entry point and the per-agent JSON envelopes.

use std::io::Read;

use crate::rewrite_decide::{looks_like_env_assignment, maybe_rewrite};
use crate::rewrite_gate::Gate;

/// Run the rewrite logic. Called from main.rs. `agent_flag` is the
/// `--caller <label>` set by the installing hook template — the
/// shell-agnostic attribution channel (the `TRS_AGENT=x` command prefix is
/// POSIX-only; PowerShell/cmd parse it as a bogus command name).
pub(crate) fn run_rewrite(agent_flag: Option<&str>, segments: bool, json_out: bool) {
    let Some(input) = read_input(std::io::stdin().lock()) else {
        return;
    };

    let input = input.trim();
    if input.is_empty() {
        return;
    }

    if segments {
        let segs = crate::rewrite_permissions::split_segments(input);
        println!("{}", serde_json::json!(segs));
        return;
    }

    if json_out {
        let segs = crate::rewrite_permissions::split_segments(input);
        println!(
            "{}",
            serde_json::json!({ "rewrite": maybe_rewrite(input), "segments": segs })
        );
        return;
    }

    if let Ok(json) = serde_json::from_str::<serde_json::Value>(input) {
        handle_json_protocol(&json, agent_flag);
        return;
    }

    // Plain text mode (simple command string)
    if let Some(rewritten) = maybe_rewrite(input) {
        println!("{}", rewritten);
    }
}

/// Stops at the end of the hook's JSON object: an agent that keeps the pipe
/// open would hang its own command.
fn read_input(mut from: impl Read) -> Option<String> {
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        match from.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
        let text = bytes.trim_ascii();
        if text.starts_with(b"{")
            && text.ends_with(b"}")
            && serde_json::from_slice::<serde_json::Value>(text).is_ok()
        {
            break;
        }
    }
    String::from_utf8(bytes).ok()
}

fn handle_json_protocol(json: &serde_json::Value, agent_flag: Option<&str>) {
    if let Some(response) = build_hook_response(json, agent_flag) {
        println!("{}", response);
    }
}

/// VS Code and Copilot CLI load the same `~/.copilot/hooks/trs.json`, so its
/// `--caller vscode` is said by both; Copilot CLI marks its hook processes
/// with `COPILOT_CLI=1`, which is what tells them apart.
fn copilot_cli_or(label: &'static str) -> &'static str {
    label_for_host(label, std::env::var("COPILOT_CLI").ok().as_deref())
}

fn label_for_host(label: &'static str, copilot_cli: Option<&str>) -> &'static str {
    match (label, copilot_cli) {
        ("vscode", Some("1")) => "copilot-cli",
        _ => label,
    }
}

/// Which client's hook protocol we're speaking. Each emits a different
/// envelope; `hook_event_name` identifies the client. A *missing* field
/// defaults to Claude Code (back-compat — by far the most common), but an
/// explicit name we don't recognize maps to `Unknown` so a new client's
/// envelope is never answered in a shape it may not understand.
#[derive(Clone, Copy, PartialEq)]
enum HookEvent {
    /// Claude Code — `hook_event_name: "PreToolUse"` (capitalized).
    /// Also spoken by Droid, Codex ≥0.134, Antigravity (jetski), and
    /// VS Code Copilot agent hooks.
    ClaudePreToolUse,
    /// Gemini CLI — `hook_event_name: "BeforeTool"`.
    GeminiBeforeTool,
    /// Cursor — `hook_event_name: "preToolUse"` (lowercase first letter).
    CursorPreToolUse,
    /// Mistral Vibe, known by its `--caller`: `hook_specific_output`.
    VibePreTool,
    /// An explicit `hook_event_name` we don't recognize — a client with
    /// its own envelope. Fail open: no rewrite, original command runs.
    Unknown,
}

impl HookEvent {
    fn parse(name: &str) -> Self {
        match name {
            // "" = field absent: legacy/Claude-compatible callers.
            "PreToolUse" | "" => Self::ClaudePreToolUse,
            "BeforeTool" => Self::GeminiBeforeTool,
            "preToolUse" => Self::CursorPreToolUse,
            _ => Self::Unknown,
        }
    }

    /// Label written into the TRS_AGENT env-var so history.jsonl can
    /// attribute the run. Reads the runtime env to disambiguate Antigravity
    /// from Claude (both speak the same PreToolUse envelope).
    fn agent_label(&self) -> &'static str {
        self.agent_label_from(
            std::env::var_os("ANTIGRAVITY_CONVERSATION_ID").is_some(),
            std::env::var("TRS_AGENT").ok().as_deref(),
        )
    }

    /// Codex and VS Code Copilot share Claude's `PreToolUse` envelope, so we
    /// can't tell them apart from `hook_event_name` alone. Their hook
    /// commands set `TRS_AGENT=<label>`, which we read here to attribute the
    /// run. Whitelist (not pass-through): an arbitrary inherited TRS_AGENT
    /// value must not silently relabel runs.
    fn agent_label_from(&self, has_antigravity_env: bool, trs_agent: Option<&str>) -> &'static str {
        if let Some(p) = trs_agent
            .and_then(crate::rewrite_gate::policy)
            .filter(|p| p.from_env)
        {
            return p.label;
        }
        self.agent_label_for(has_antigravity_env)
    }

    /// Pure version of `agent_label` — env state passed explicitly so tests
    /// don't have to mutate process env (which races with parallel tests).
    ///
    /// Antigravity 2.0 (IDE + CLI/`agy`) speaks `ClaudePreToolUse` because
    /// jetski uses the same envelope. We disambiguate via the
    /// `ANTIGRAVITY_CONVERSATION_ID` env var which agy sets when invoking
    /// hooks — without this, all agy runs would show up as `claude` in
    /// `trs stats --by-agent`.
    fn agent_label_for(&self, has_antigravity_env: bool) -> &'static str {
        match self {
            Self::GeminiBeforeTool => "gemini",
            Self::CursorPreToolUse => "cursor",
            Self::ClaudePreToolUse if has_antigravity_env => "antigravity",
            Self::ClaudePreToolUse => "claude",
            Self::VibePreTool => "vibe",
            Self::Unknown => "unknown",
        }
    }
}

/// Build the JSON response for the current hook event, or `None` to emit
/// nothing (the agent runs the original command unchanged). All clients
/// share the same input envelope (`tool_input.command`) but expect
/// different output shapes:
///   Claude Code → hookSpecificOutput.updatedInput, the full input with `command` replaced
///   Gemini CLI  → hookSpecificOutput.tool_input.command (+ top-level `decision`)
///   Cursor      → top-level `updated_input.command` (a hook `allow` never approves)
fn build_hook_response(
    json: &serde_json::Value,
    agent_flag: Option<&str>,
) -> Option<serde_json::Value> {
    let cmd = json
        .get("tool_input")
        .and_then(|ti| ti.get("command"))
        .and_then(|c| c.as_str())?;
    // `--caller` from the hook template wins over envelope/env inference.
    let flag_label = agent_flag
        .and_then(crate::rewrite_gate::policy)
        .map(|p| copilot_cli_or(p.label));

    let event_name = json
        .get("hook_event_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let event = match flag_label {
        Some("vibe") => HookEvent::VibePreTool,
        _ => HookEvent::parse(event_name),
    };

    // Unrecognized client envelope: fail open instead of guessing Claude's
    // response shape — a client that doesn't understand it can hard-fail the
    // tool call (seen with pre-0.134 Codex "unsupported updatedInput"). The
    // original command runs unchanged; the zero-cost history entry surfaces
    // the new client in `stats --by-agent` so we can add real support.
    if event == HookEvent::Unknown {
        // cfg-gated so unit tests exercising this path don't append to the
        // user's real history.jsonl.
        #[cfg(not(test))]
        crate::tracker::log_bypass(cmd, Some("unknown"));
        eprintln!("trs rewrite: unrecognized hook_event_name \"{event_name}\", passing through");
        return None;
    }

    // Bypass telemetry — log the agent-attributed observation before the
    // short-circuit so `stats --by-agent` can surface per-agent rates.
    let tool = json.get("tool_name").and_then(|v| v.as_str());
    let mut label = flag_label.unwrap_or_else(|| copilot_cli_or(event.agent_label()));
    // No `--caller` and Claude's envelope: an older Droid/Devin hook is told
    // apart from Claude by its tool name; an unknown name is a guess.
    let mut guessed = false;
    if let (None, "claude", Some(t)) = (flag_label, label, tool) {
        match crate::rewrite_gate::by_tool(t) {
            Some(p) => label = p.label,
            None => guessed = true,
        }
    }
    if cmd_bypasses_trs(cmd) {
        crate::tracker::log_bypass(cmd, Some(label));
        return None;
    }
    crate::rewrite_hook_skip::block(cmd);
    // trs prints once the command ends; a background one is read while it runs.
    if json["tool_input"]["run_in_background"] == true || from_a_script(json) {
        return None;
    }

    // Unit tests must not write to the user's folder.
    if !cfg!(test) {
        crate::read_log::note(cmd, json, label);
    }

    let caller = crate::rewrite_decide::Caller {
        search_is_function: label == "claude",
    };
    // Cheap decisions first: the gate below reads the agent's settings files.
    // An agent that types `trs` itself (Codex, told to by AGENTS.md) got no
    // rewrite, so its runs lost their label; tag them anyway.
    let rewritten = match crate::rewrite_decide::maybe_rewrite_with(cmd, caller) {
        Some(r) => r,
        None if tag_with_agent(cmd, label, None) != cmd => cmd.to_string(),
        None => return None,
    };
    if git_in_claude_worktree(json.get("cwd").and_then(|v| v.as_str()), cmd) {
        return None;
    }
    if label == "claude" && crate::rewrite_paths::has_unread_script(cmd) {
        return None;
    }
    // Agents match their permission rules against the rewritten command, so
    // the hook applies them to the original one (rewrite_gate.rs).
    let gate = crate::rewrite_gate::gate_for(label, cmd, json);
    if gate == Gate::Skip {
        return None;
    }
    // A guessed agent is never approved.
    let gate = if gate == Gate::Allow && guessed {
        Gate::Defer
    } else {
        gate
    };
    // The repeated-output marker needs the session; no env prefix on Windows.
    // Last, because it reads the transcript.
    let ctx = crate::rewrite_gate::policy(label)
        .filter(|p| p.context && !cfg!(windows))
        .and_then(|_| crate::repeat_output::enter_context(json));
    let rewritten = tag_with_agent(&rewritten, label, ctx.as_deref());
    if !crate::rewrite_guard::accepted(cmd, &rewritten) {
        return None;
    }

    let response = match event {
        // Handled above; kept here so the match stays exhaustive if the
        // early return ever moves.
        HookEvent::Unknown => return None,
        // Gemini ignores a hook `decision: "allow"`; the rewrite applies without one.
        HookEvent::GeminiBeforeTool => serde_json::json!({
            "systemMessage": "trs auto-rewrite",
            "hookSpecificOutput": {
                "tool_input": { "command": rewritten }
            }
        }),
        HookEvent::CursorPreToolUse => serde_json::json!({
            "updated_input": input_with_command(json, rewritten)
        }),
        HookEvent::VibePreTool => serde_json::json!({
            "system_message": "trs auto-rewrite",
            "hook_specific_output": {
                "tool_input": input_with_command(json, rewritten)
            }
        }),
        HookEvent::ClaudePreToolUse => {
            let mut out = serde_json::json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "updatedInput": input_with_command(json, rewritten)
                }
            });
            if gate == Gate::Allow {
                out["hookSpecificOutput"]["permissionDecision"] = "allow".into();
                out["hookSpecificOutput"]["permissionDecisionReason"] = "trs auto-rewrite".into();
            }
            out
        }
    };
    Some(response)
}

/// A call made by a script of the model, which reads the output itself and may
/// parse it. Claude Code marks those by the prefix of the id.
fn from_a_script(json: &serde_json::Value) -> bool {
    json["tool_use_id"]
        .as_str()
        .is_some_and(|id| id.starts_with("toolu_cc_") || id.starts_with("repl_"))
}

/// The updated input replaces the whole original: sending `command` alone made
/// Claude Code drop `run_in_background` and `timeout`.
fn input_with_command(json: &serde_json::Value, command: String) -> serde_json::Value {
    let mut input = json["tool_input"].clone();
    input["command"] = command.into();
    input
}

/// Claude's worktree guard refuses `trs git …` inside `.claude/worktrees/*`
/// ("cannot be shown not to be git"), so git commands there run unwrapped.
fn git_in_claude_worktree(cwd: Option<&str>, cmd: &str) -> bool {
    let in_worktree = cwd.is_some_and(|c| c.replace('\\', "/").contains("/.claude/worktrees/"));
    in_worktree
        && crate::rewrite_permissions::split_segments(cmd)
            .iter()
            .any(|seg| {
                crate::rewrite_permissions::strip_env(seg)
                    .split_whitespace()
                    .next()
                    .is_some_and(|w| crate::text_util::cmd_basename(w) == "git")
            })
}

/// True when `cmd` is bypassing trs via a `TRS_SKIP=` or `TRS_DISABLE=`
/// env-var prefix. Walks leading `NAME=value` tokens because shells
/// accept multiple assignments before the command (`FOO=1 TRS_SKIP=1
/// git status`). Also strips a leading `env [-...] [NAME=value...]`
/// invocation so `env TRS_DISABLE=1 npx tsc` is recognized too.
fn cmd_bypasses_trs(cmd: &str) -> bool {
    let mut rest = cmd.trim_start();
    // Strip a leading `env` invocation: `env [-i|-u VAR|--] [NAME=val...]`
    // (or `/usr/bin/env`, the absolute form the user's shell may resolve
    // to) is functionally equivalent to bare `NAME=val ...` for our
    // bypass detection.
    let env_stripped = rest
        .strip_prefix("env ")
        .or_else(|| rest.strip_prefix("/usr/bin/env "));
    if let Some(after) = env_stripped {
        rest = after.trim_start();
        while let Some(tok) = rest.split_whitespace().next() {
            if !(tok.starts_with('-') || looks_like_env_assignment(tok)) {
                break;
            }
            if tok.starts_with("TRS_SKIP=") || tok.starts_with("TRS_DISABLE=") {
                return true;
            }
            rest = rest[tok.len()..].trim_start();
        }
    }
    loop {
        if rest.starts_with("TRS_SKIP=") || rest.starts_with("TRS_DISABLE=") {
            return true;
        }
        let Some(space_at) = rest.find(char::is_whitespace) else {
            return false;
        };
        let token = &rest[..space_at];
        if !looks_like_env_assignment(token) {
            return false;
        }
        rest = rest[space_at..].trim_start();
    }
}

/// Prefix `cmd` with `TRS_AGENT=<label>` (and `TRS_CTX=<key>`) so the downstream `trs <cmd>`
/// execution can attribute the run. POSIX shells strip the leading
/// `VAR=value` assignment before exec; PowerShell/cmd do NOT — they treat
/// `TRS_AGENT=opencode` as a command name (issue #53). So on Windows we emit
/// the bare `trs <cmd>` (attribution is lost there, but the command runs).
fn tag_with_agent(cmd: &str, agent: &str, ctx: Option<&str>) -> String {
    let tags = match ctx {
        Some(key) => format!("TRS_AGENT={agent} {}={key}", crate::repeat_output::CTX_ENV),
        None => format!("TRS_AGENT={agent}"),
    };
    tag_segments(cmd, &tags, cfg!(windows))
}

/// Pure core of `tag_with_agent` — `is_windows` passed explicitly so both
/// branches are testable on any platform.
#[cfg(test)]
pub(crate) fn tag_with_agent_for(cmd: &str, agent: &str, is_windows: bool) -> String {
    tag_segments(cmd, &format!("TRS_AGENT={agent}"), is_windows)
}

fn tag_segments(cmd: &str, tags: &str, is_windows: bool) -> String {
    if is_windows {
        return cmd.to_string();
    }
    // Chains: an env prefix on the FIRST segment never reaches the later
    // ones, so tag every segment that invokes trs. Quote-aware: a ` && ` or
    // ` trs ` inside a commit message is text, not a segment.
    let trs = crate::rewrite_decide::trs_bin();
    if !crate::rewrite_guard::words(cmd).contains(&trs.as_str()) {
        return cmd.to_string();
    }
    crate::rewrite_decide::split_and_chain(cmd)
        .into_iter()
        .map(|seg| {
            // `trs` as an argument (`grep trs f`) is not a run of trs.
            let command = crate::rewrite_permissions::strip_wrappers(seg);
            let invokes_trs = command.split_whitespace().next() == Some(trs.as_str());
            if invokes_trs && !seg.starts_with("TRS_AGENT=") {
                format!("{tags} {seg}")
            } else {
                seg.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" && ")
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rewrite_ctx_tests.rs"]
mod ctx_tests;
