//! `trs uninstall`: remove trs hooks, plugins, rules, and output-saver
//! blocks from agent configs. Interactive by default; flags shortcut the
//! prompt for scripts.

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::init::{file_has_any_trs_marker, AiTool};
use crate::init_templates::{CODEX_AGENTS_SENTINEL_END, CODEX_AGENTS_SENTINEL_START};
use crate::output_saver_core::Agent;
use crate::uninstall_scrub::{
    delete_plugin_file, delete_rules_file, has_output_saver_installed, is_json,
    is_trs_plugin_dir_file, output_saver_agent_id, remove_between_sentinels,
    remove_every_output_saver, remove_output_saver, remove_output_saver_of, scrub_trs_from_json,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct UninstallOpts {
    pub all: bool,
    pub output_saver: bool,
    pub dry_run: bool,
    pub yes: bool,
}

const DRY_RUN_NOTE: &str = "note: dry-run: nothing was written. Re-run without --dry-run to apply.";

/// Exit 1 if something trs wrote is still there.
pub(crate) fn run_uninstall(tool: Option<&str>, opts: UninstallOpts) {
    if !uninstall(tool, opts) {
        std::process::exit(1);
    }
}

/// False if something could not be removed, here and in what it calls.
fn uninstall(tool: Option<&str>, opts: UninstallOpts) -> bool {
    if opts.output_saver {
        return run_output_saver_only(tool, opts);
    }
    if opts.all {
        return run_all(opts);
    }
    if let Some(name) = tool {
        let Some(t) = AiTool::from_str(name) else {
            eprintln!("Unknown tool: '{name}'. Supported: {}", AiTool::all_names());
            std::process::exit(2);
        };
        if !opts.yes
            && !opts.dry_run
            && !crate::prompt::confirm(&format!("Remove trs from {}?", t.name()), "pass --yes")
        {
            println!("aborted");
            return true;
        }
        return uninstall_one(&t, opts);
    }
    run_interactive(opts)
}

fn run_all(opts: UninstallOpts) -> bool {
    if !opts.yes
        && !opts.dry_run
        && !crate::prompt::confirm("Remove trs from EVERY detected agent?", "pass --yes")
    {
        println!("aborted");
        return true;
    }
    uninstall_tools(&AiTool::all_tools().iter().collect::<Vec<_>>(), opts)
}

/// Every tool given, then the output-saver of agents that `trs init` does not
/// know (Grok Build CLI, Kiro).
fn uninstall_tools(tools: &[&AiTool], opts: UninstallOpts) -> bool {
    let tools_ok = uninstall_each(tools, opts);
    let done: Vec<&str> = tools
        .iter()
        .filter_map(|t| output_saver_agent_id(t))
        .collect();
    let blocks_ok = remove_every_output_saver(&done, opts.dry_run);
    print_dry_run_note(opts);
    tools_ok && blocks_ok
}

fn uninstall_each(tools: &[&AiTool], opts: UninstallOpts) -> bool {
    let mut ok = true;
    for tool in tools {
        ok &= uninstall_one(tool, opts);
    }
    ok
}

fn run_output_saver_only(tool: Option<&str>, opts: UninstallOpts) -> bool {
    let agent = match tool.map(output_saver_named) {
        Some(Err(nothing_to_remove)) => {
            println!("{nothing_to_remove}");
            return true;
        }
        named => named.and_then(Result::ok),
    };
    let whose = agent.map_or("every agent that has it", |a| a.display);
    if !opts.yes
        && !opts.dry_run
        && !crate::prompt::confirm(
            &format!("Remove the trs output-saver block from {whose}?"),
            "pass --yes",
        )
    {
        println!("aborted");
        return true;
    }
    let ok = match agent {
        Some(agent) => remove_output_saver_of(agent, opts.dry_run),
        None => remove_every_output_saver(&[], opts.dry_run),
    };
    print_dry_run_note(opts);
    ok
}

/// The installed output-saver of the agent called `name`, or why there is none.
/// It may be one that `trs init` does not know (Grok Build CLI, Kiro).
fn output_saver_named(name: &str) -> Result<&'static Agent, String> {
    let id = match AiTool::from_str(name) {
        Some(tool) => output_saver_agent_id(&tool).ok_or_else(|| no_saver_of_its_own(&tool))?,
        None => name,
    };
    let agent = crate::output_saver::agent_or_exit(id);
    if has_output_saver_installed(agent.id) {
        Ok(agent)
    } else {
        Err(format!("{} has no output-saver to remove.", agent.display))
    }
}

fn no_saver_of_its_own(tool: &AiTool) -> String {
    let name = tool.name();
    match tool {
        AiTool::Antigravity | AiTool::AntigravityCLI => format!(
            "{name} uses the output-saver of Gemini CLI. To remove it from both: \
             trs uninstall gemini --output-saver"
        ),
        _ => format!("{name} has no output-saver of its own."),
    }
}

fn print_dry_run_note(opts: UninstallOpts) {
    if opts.dry_run {
        eprintln!("{}", DRY_RUN_NOTE);
    }
}

fn run_interactive(opts: UninstallOpts) -> bool {
    let tools = AiTool::all_tools();
    let installed: Vec<&AiTool> = tools.iter().filter(|t| has_trs_artifacts(t)).collect();
    let blocks = crate::output_saver_core::AGENTS
        .iter()
        .any(|a| has_output_saver_installed(a.id));
    if installed.is_empty() && !blocks {
        println!("No trs installation detected. Nothing to remove.");
        return true;
    }

    println!("trs uninstall: interactive\n");
    println!("Installed:");
    for (i, t) in installed.iter().enumerate() {
        println!("  [{}] {:<20} {}", i + 1, t.name(), t.target_label());
    }
    println!("  [s] output-saver blocks only (preserve hooks)");
    println!("  [a] all of the above");
    println!("  [q] quit");
    print!("\nPick (e.g. 1,3 or 'a'): ");
    let _ = io::stdout().flush();

    let line = crate::prompt::answer()
        .unwrap_or_else(|| crate::prompt::no_answer("name a tool, or pass --all --yes"));
    let pick = line.trim();
    if pick.is_empty() || pick == "q" {
        println!("aborted");
        return true;
    }

    if pick == "s" {
        return run_output_saver_only(None, UninstallOpts { yes: true, ..opts });
    }
    if pick == "a" {
        return uninstall_tools(&installed, opts);
    }

    let selected: Vec<&AiTool> = pick
        .split(',')
        .filter_map(|tok| {
            let n: usize = tok.trim().parse().ok()?;
            if n >= 1 && n <= installed.len() {
                Some(*installed.get(n - 1)?)
            } else {
                None
            }
        })
        .collect();
    if selected.is_empty() {
        eprintln!("no valid selection, aborting");
        return true;
    }
    let ok = uninstall_each(&selected, opts);
    print_dry_run_note(opts);
    ok
}

/// Per-tool uninstall — dispatches by install surface. Walks every path
/// the install path could have written to. Silent when nothing matches.
fn uninstall_one(tool: &AiTool, opts: UninstallOpts) -> bool {
    let mut actions: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for path in candidate_paths(tool) {
        let result = if is_trs_plugin_dir_file(&path) {
            // Files under a dir named trs/trs-rewrite are ours by
            // location — delete, never scrub (the OpenClaw manifest is
            // .json but has no `hooks` key to scrub).
            delete_plugin_file(&path, opts.dry_run)
        } else if is_json(&path) {
            scrub_trs_from_json(&path, opts.dry_run)
        } else if path.ends_with("AGENTS.md") {
            remove_between_sentinels(
                &path,
                CODEX_AGENTS_SENTINEL_START,
                CODEX_AGENTS_SENTINEL_END,
                opts.dry_run,
            )
        } else if path.ends_with("hooks.toml") {
            remove_between_sentinels(
                &path,
                crate::init_templates::VIBE_SENTINEL_START,
                crate::init_templates::VIBE_SENTINEL_END,
                opts.dry_run,
            )
        } else if path.ends_with("GEMINI.md") {
            // v0.6.6+ Antigravity rules block. The sentinels keep it from
            // being mistaken for the Gemini CLI output-saver `@trs.md`
            // import line (which lives in the same file but is managed
            // separately by `output_saver::remove_agent`).
            remove_between_sentinels(
                &path,
                crate::init_templates::ANTIGRAVITY_RULES_SENTINEL_START,
                crate::init_templates::ANTIGRAVITY_RULES_SENTINEL_END,
                opts.dry_run,
            )
        } else if path.extension().and_then(|e| e.to_str()) == Some("ts") {
            delete_plugin_file(&path, opts.dry_run)
        } else {
            delete_rules_file(&path, opts.dry_run)
        };
        match result {
            Ok(Some(msg)) => actions.push(msg),
            Ok(None) => {}
            Err(e) => errors.push(format!("{}: {}", path.display(), e)),
        }
    }

    match crate::sandbox_grant::on_uninstall(tool, opts.dry_run) {
        Some(Ok(msg)) => actions.push(msg),
        Some(Err(e)) => errors.push(format!("sandbox: {}", e)),
        None => {}
    }

    // Imported agents — only act when output-saver is actually installed.
    if let Some(agent_id) = output_saver_agent_id(tool) {
        if has_output_saver_installed(agent_id) {
            match remove_output_saver(agent_id, opts.dry_run) {
                Ok(msg) => actions.push(msg),
                Err(e) => errors.push(format!("output-saver: {}", e)),
            }
        }
    }

    if actions.is_empty() && errors.is_empty() {
        return true;
    }
    let nothing_removed = actions.is_empty();
    // v1 leaves the OpenClaw/Hermes config enable entries alone — they
    // point at removed files harmlessly. Tell the user how to finish.
    match tool {
        AiTool::OpenClaw => actions.push(
            "note: remove `plugins.entries.trs` from ~/.openclaw/openclaw.json manually if desired"
                .to_string(),
        ),
        AiTool::Hermes => actions.push(
            "note: remove `trs-rewrite` from plugins.enabled in ~/.hermes/config.yaml manually if desired"
                .to_string(),
        ),
        _ => {}
    }
    let verb = if opts.dry_run {
        "would remove from"
    } else if nothing_removed {
        "could not be removed from"
    } else {
        "removed from"
    };
    println!("trs {} {}:", verb, tool.name());
    for msg in &actions {
        println!("  - {}", msg);
    }
    for e in &errors {
        eprintln!("  ! {}", e);
    }
    errors.is_empty()
}

/// Every path this tool's install could have written — both the
/// `~/.tool/...` (global) and `./.tool/...` (project-local) variants so
/// uninstall catches installs run from either flag.
fn candidate_paths(tool: &AiTool) -> Vec<PathBuf> {
    let home = crate::init::home_dir().ok();
    let mut v: Vec<PathBuf> = Vec::new();
    let mut push_home = |rel: &str| {
        if let Some(h) = &home {
            v.push(crate::agent_home::path(h, rel));
        }
    };
    match tool {
        AiTool::Claude => {
            push_home(".claude/hooks.json");
            push_home(".claude/settings.json");
            v.push(PathBuf::from(".claude/settings.json"));
            v.push(PathBuf::from(".claude/settings.local.json"));
            v.push(PathBuf::from("hooks/hooks.json"));
        }
        AiTool::Gemini => {
            push_home(".gemini/settings.json");
            v.push(PathBuf::from(".gemini/settings.json"));
        }
        AiTool::Cursor => {
            push_home(".cursor/hooks.json");
            v.push(PathBuf::from(".cursor/hooks.json"));
        }
        AiTool::Droid => {
            push_home(".factory/settings.json");
            v.push(PathBuf::from(".factory/settings.json"));
        }
        AiTool::OpenCode => {
            push_home(".config/opencode/plugins/trs.ts");
            v.push(PathBuf::from(".opencode/plugins/trs.ts"));
        }
        AiTool::Kilo => {
            push_home(".config/kilo/plugins/trs.ts");
            v.push(PathBuf::from(".kilo/plugins/trs.ts"));
        }
        AiTool::Pi => {
            push_home(".pi/agent/extensions/trs.ts");
            v.push(PathBuf::from(".pi/extensions/trs.ts"));
        }
        AiTool::Codex => {
            if let Some(h) = &home {
                let dir = crate::codex::dir(h);
                v.push(dir.join("AGENTS.md"));
                v.push(dir.join("hooks.json"));
            }
            v.push(PathBuf::from("AGENTS.md"));
        }
        AiTool::Antigravity | AiTool::AntigravityCLI => {
            // Antigravity reads ~/.gemini even when GEMINI_CLI_HOME moved Gemini.
            if let Some(h) = &home {
                v.push(h.join(".gemini/GEMINI.md"));
            }
        }
        AiTool::Devin => {
            v.push(PathBuf::from(".devin/rules/trs.md"));
            v.push(PathBuf::from(".windsurfrules"));
        }
        AiTool::VsCode => {
            push_home(".copilot/hooks/trs.json");
            v.push(PathBuf::from(".github/hooks/trs.json"));
        }
        AiTool::OpenClaw => {
            push_home(".openclaw/plugins/trs/openclaw.plugin.json");
            push_home(".openclaw/plugins/trs/index.js");
        }
        AiTool::Hermes => {
            // Honors HERMES_HOME the same way the installer does.
            if let Ok(h) = crate::init_install_plugins::hermes_home() {
                v.push(h.join("plugins/trs-rewrite/__init__.py"));
                v.push(h.join("plugins/trs-rewrite/plugin.yaml"));
            }
        }
        // Same project AGENTS.md as Codex — sentinel scrub is shared.
        AiTool::Zed => v.push(PathBuf::from("AGENTS.md")),
        AiTool::Trae => {
            push_home(".trae/hooks.json");
            v.push(PathBuf::from(".trae/hooks.json"));
        }
        AiTool::Vibe => push_home(crate::init_templates::VIBE_HOOKS_FILE),
        AiTool::DevinCLI => {
            // JSON merge target — scrub_trs_from_json drops the `trs rewrite`
            // entry and preserves the user's model/org_id/theme config.
            push_home(".config/devin/config.json");
            v.push(PathBuf::from(".devin/config.json"));
        }
    }
    v.sort();
    v.dedup();
    v
}

fn has_trs_artifacts(tool: &AiTool) -> bool {
    candidate_paths(tool).iter().any(|p| {
        if !p.exists() {
            return false;
        }
        // Plugin files (`.ts`, or anything in a trs/trs-rewrite plugin
        // dir) are 100% ours by name — existence is enough.
        if p.extension().and_then(|e| e.to_str()) == Some("ts") || is_trs_plugin_dir_file(p) {
            return true;
        }
        fs::read_to_string(p)
            .map(|c| file_has_any_trs_marker(&c))
            .unwrap_or(false)
    })
}
