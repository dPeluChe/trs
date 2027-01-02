//! `trs output-saver` — install a compact set of output-reduction rules
//! into the user's agent configs.
//!
//! trs already compresses what agents SEE (command output → compact form
//! via `trs rewrite`). This module handles the symmetric problem: what
//! agents EMIT. By dropping a short rules block into each agent's global
//! config we steer replies away from preambles ("Sure!"), narration
//! ("Now I will…"), and other low-signal filler.
//!
//! Design choices worth knowing:
//!
//! - **Check-first, install-on-demand.** Plain `trs output-saver` runs a
//!   read-only scan and prints what would change. `--install` is the
//!   explicit opt-in. This mirrors what audit-docs does for bloat — we
//!   never silently rewrite someone's config.
//! - **Imports where possible, inline where not.** Claude Code and
//!   Gemini CLI support `@file.md` imports, so we drop a standalone
//!   file and append one import line. Codex and Windsurf are plain
//!   markdown — we append the block wrapped in HTML-comment sentinels
//!   so re-install is idempotent.
//! - **Skip plugin-based agents.** Droid/OpenCode/Kilo/Antigravity have
//!   no global rules mechanism we can target without writing into user
//!   project files. We say so explicitly rather than pretending.
//!
//! `BLOCK` is deliberately short: each reply rule passed a pre-registered A/B;
//! the comment rule is unmeasured and covers what they don't.
//! Results: `docs/features/output-saver.md` § "Measuring impact".

/// The rules block itself — exposed as a macro so `init_templates.rs`
/// can splice it into `const &str` templates via `concat!`. Const-valued
/// `&str` constants cannot be composed in `concat!` across modules in
/// Rust, hence the macro form. `BLOCK` below re-materializes the same
/// literal for runtime callers.
use crate::sentinel::trs_sentinels;
#[macro_export]
macro_rules! output_saver_block_literal {
    () => {
        r#"## Output saver: keep replies cheap

Keep things simple. Before you name a file path, function, setting or URL,
check that it exists. Reply to the person concisely.

## Code authoring

These apply to the code you write.

- Comments: none by default. If one is truly needed, write a terse WHY-only
  note (not a walkthrough), at most 3 lines, ~200 characters. Never
  paragraph docstrings or restate the code. A longer logic explanation goes
  to docs/ with a one-line pointer in the comment.
  - BAD: 8 lines narrating the algorithm step by step.
  - GOOD: `// OCC retry: Convex aborts concurrent writes; 3 attempts fit real load`

User instructions always override these rules."#
    };
}

pub(crate) const BLOCK: &str = output_saver_block_literal!();

trs_sentinels!(SENTINEL_START, SENTINEL_END, "output-saver");

/// Import filename used by Claude Code and Gemini CLI when we install
/// as a standalone file + `@import` line.
pub(crate) const IMPORT_FILENAME: &str = "trs.md";

/// Previous filename — migrated to IMPORT_FILENAME on install/refresh.
pub(crate) const IMPORT_FILENAME_LEGACY: &str = "trs-output-saver.md";

/// Wrap the block with a banner suitable for a standalone file (used
/// when the agent supports `@imports`).
///
/// Hook-context only. This file lands in agents whose shell output is
/// already routed through trs by a pre-tool hook (Claude, Gemini,
/// Cursor; same shape used for InlineFile agents whose AGENTS.md is
/// auto-loaded). The agent doesn't need to know how to invoke trs —
/// the hook handles every command transparently. Earlier versions of
/// this template documented `trs raw` and `TRS_SKIP=1` as escape
/// hatches; in practice agents reached for them defensively on
/// routine commands (`TRS_SKIP=1 grep …`, `TRS_SKIP=1 npm test`),
/// throwing away 60–99% of the savings the hook just bought. Mere
/// visibility of a bypass option created the temptation, so we no
/// longer mention them. One short defensive line keeps the agent
/// from misreading compact output as garbled — that's the entire
/// trs-awareness budget. Bypass mechanisms still exist for humans
/// (see `trs --help` / public docs); they just aren't promoted to
/// the model. No-hook agents (Codex / Antigravity / Windsurf) get a
/// different template via `init_templates.rs` that does prescribe
/// the `trs <cmd>` prefix, since there's no hook to do it for them.
pub(crate) fn standalone_file() -> String {
    format!(
        "# trs: token-reducing shell\n\n\
         Installed by `trs output-saver --install`. Remove with\n\
         `trs output-saver --remove` or delete this file plus the\n\
         `@{}` import line in the parent config.\n\n\
         ## Shell output\n\n\
         Shell command output is automatically routed through trs (a\n\
         token-reduction hook) and may appear in compact form: repetition\n\
         and noise collapsed, signal kept. When trs leaves something out\n\
         it says so, and where the rest is: `(x3)` is a line repeated 3\n\
         times in a row, `…[minified, 4184 chars]…` is a cut dense line,\n\
         and a `[trs] full output: <path>` line says where the raw\n\
         output is saved. Treat what arrives as authoritative and write\n\
         normal shell commands; if you need what was cut, read that path\n\
         instead of re-running the command. `[trs] unchanged` means the\n\
         command printed exactly what it printed earlier in this\n\
         conversation: use that copy.\n\n\
         Read a file once: one already in this conversation and not\n\
         changed since needs no second read, and after an edit read\n\
         only the lines around the change.\n\n\
         A failed command always says so: the summary never reports\n\
         success for a non-zero exit, and a `[trs] exit N` line carries\n\
         the real status, plus a path to the raw output if one was\n\
         saved (`--json`: `exit_code`, `full_output`). Redirecting to\n\
         a file (`> out.log`, `| tee`) skips compression, so that file\n\
         holds the command's raw output.\n\n\
         {}\n",
        IMPORT_FILENAME, BLOCK
    )
}

/// Wrap the block in sentinels for idempotent inline installs.
pub(crate) fn sentinel_wrapped() -> String {
    format!("\n{}\n\n{}\n\n{}\n", SENTINEL_START, BLOCK, SENTINEL_END)
}

/// Which global-config location we target per agent. `None` = the agent
/// has no global rules mechanism we can safely write to; we skip it.
// Targets + scan/verify/install/remove live in output_saver_core; re-exported
// so callers keep using `crate::output_saver::*`.
pub(crate) use crate::output_saver_core::{
    install_agent, remove_agent, replace_between, scan_agent, verify_agent, Agent, Status,
    VerifyStatus, AGENTS,
};

/// The agent with this id. Any other name ends trs with the list and exit 2.
pub(crate) fn agent_or_exit(id: &str) -> &'static Agent {
    AGENTS.iter().find(|a| a.id == id).unwrap_or_else(|| {
        let ids: Vec<&str> = AGENTS.iter().map(|known| known.id).collect();
        eprintln!("Unknown agent: '{id}'. Supported: {}", ids.join(", "));
        std::process::exit(2);
    })
}

/// Entry point called from main.rs. Modes are mutually exclusive —
/// `--print` wins, then `--verify`, `--remove`, `--refresh`, `--install`;
/// default is a read-only scan.
pub(crate) fn run(
    agent: Option<&str>,
    install: bool,
    remove: bool,
    print: bool,
    refresh: bool,
    verify: bool,
) {
    if print {
        println!("{}", BLOCK);
        return;
    }

    let targets: Vec<&str> = match agent {
        Some(a) => vec![agent_or_exit(a).id],
        None => AGENTS.iter().map(|a| a.id).collect(),
    };

    if verify {
        run_verify(&targets);
        return;
    }

    if remove {
        run_remove(&targets);
        return;
    }

    if refresh {
        run_refresh(&targets);
        return;
    }

    if install {
        run_install(&targets);
        return;
    }

    run_scan(&targets);
}

/// `--verify`: per-agent, does the installed block byte-match the current
/// canonical text? This is the "did every agent pick up the skill?" check —
/// stronger than the scan, which only asks "is *something* installed". Exits
/// non-zero when any agent has **drifted** (stale block) so it can gate a
/// post-upgrade check in scripts/CI. Not-installed / not-detected are not
/// failures — the user simply hasn't opted in there.
fn run_verify(targets: &[&str]) {
    use crate::output_saver_core::{verify_agent, VerifyStatus};
    println!("trs output-saver: verify\n");
    let (mut loaded, mut drifted, mut not_installed, mut other) = (0, 0, 0, 0);

    for id in targets {
        let display = agent_display(id);
        match verify_agent(id) {
            VerifyStatus::Ok => {
                println!("  + {:<18}  loaded (matches canonical)", display);
                loaded += 1;
            }
            VerifyStatus::Drifted => {
                println!(
                    "  ~ {:<18}  drifted, run `trs output-saver --refresh`",
                    display
                );
                drifted += 1;
            }
            VerifyStatus::NotInstalled => {
                println!("  . {:<18}  not installed", display);
                not_installed += 1;
            }
            VerifyStatus::NotDetected => {
                println!("  - {:<18}  not detected", display);
                other += 1;
            }
            VerifyStatus::Unsupported => {
                println!("  ~ {:<18}  unsupported (no global rules target)", display);
                other += 1;
            }
        }
    }

    println!();
    println!(
        "  {} loaded · {} drifted · {} not installed · {} n/a",
        loaded, drifted, not_installed, other
    );
    if drifted > 0 {
        println!();
        println!(
            "  {} agent(s) have a stale block. Run `trs output-saver --refresh` \
             to update them to the current rules.",
            drifted
        );
        // Non-zero so post-upgrade scripts can catch drift.
        std::process::exit(1);
    }
    if loaded == 0 {
        println!();
        println!("  Nothing loaded yet. `trs output-saver --install` adds the block.");
    }
}

fn agent_display(id: &str) -> &'static str {
    AGENTS
        .iter()
        .find(|a| a.id == id)
        .map(|a| a.display)
        .unwrap_or("<unknown>")
}

fn run_scan(targets: &[&str]) {
    println!("trs output-saver: scan\n");
    let mut installable = Vec::new();
    let mut already = 0;
    let mut unsupported = 0;
    let mut not_detected = 0;

    for id in targets {
        let display = agent_display(id);
        match scan_agent(id) {
            Status::AlreadyInstalled => {
                println!("  + {:<18}  already installed", display);
                already += 1;
            }
            Status::NotInstalled => {
                println!("  . {:<18}  not yet installed", display);
                installable.push(*id);
            }
            Status::NotDetected => {
                println!("  - {:<18}  not detected", display);
                not_detected += 1;
            }
            Status::Unsupported { reason } => {
                println!("  ~ {:<18}  skipped ({})", display, reason);
                unsupported += 1;
            }
        }
    }

    println!();
    println!(
        "  {} installable, {} already installed, {} not detected, {} unsupported",
        installable.len(),
        already,
        not_detected,
        unsupported
    );

    if !installable.is_empty() {
        println!();
        println!("To install, re-run with --install:");
        if installable.len() == targets.len() || targets.len() == AGENTS.len() {
            println!("  trs output-saver --install");
        } else {
            for id in &installable {
                println!("  trs output-saver {} --install", id);
            }
        }
    }

    println!();
    println!("To see the block before installing:  trs output-saver --print");
    println!("To remove a previous install:         trs output-saver --remove");
    println!();
    println!("More: https://github.com/dPeluChe/trs/blob/main/docs/features/output-saver.md");
}

/// Antigravity IDE and CLI share ~/.gemini/trs.md: name the file once.
fn once(seen: &mut Vec<(String, String)>, display: &str, msg: String) -> String {
    if let Some((_, first)) = seen.iter().find(|(m, _)| *m == msg) {
        return format!("same file as {}", first);
    }
    seen.push((msg.clone(), display.to_string()));
    msg
}

fn run_install(targets: &[&str]) {
    println!("trs output-saver: install\n");
    let mut seen = Vec::new();
    let mut wrote = 0;
    let mut skipped = 0;
    let mut failed = false;
    for id in targets {
        let display = agent_display(id);
        match scan_agent(id) {
            Status::NotDetected => {
                println!("  - {:<18}  skipped (not detected)", display);
                skipped += 1;
                continue;
            }
            Status::Unsupported { reason } => {
                println!("  ~ {:<18}  skipped ({})", display, reason);
                skipped += 1;
                continue;
            }
            _ => {}
        }
        match install_agent(id) {
            Ok(msg) => {
                println!("  + {:<18}  {}", display, once(&mut seen, display, msg));
                wrote += 1;
            }
            Err(e) => {
                eprintln!("  ! {}  install failed: {}", display, e);
                failed = true;
            }
        }
    }
    println!();
    println!("  {} installed, {} skipped", wrote, skipped);
    if wrote > 0 {
        eprintln!(
            "note: restart any open agent sessions so the updated rules are \
             re-read from disk."
        );
    }
    if failed {
        std::process::exit(1);
    }
}

/// Re-install the block only where `scan_agent` already reports
/// `AlreadyInstalled`. Agents that don't have it yet are skipped —
/// this is the path `trs upgrade` calls to pick up template changes
/// without adding the block to agents the user never opted in for.
fn run_refresh(targets: &[&str]) {
    println!("trs output-saver: refresh\n");
    let mut seen = Vec::new();
    let mut refreshed = 0;
    let mut skipped_not_present = 0;
    let mut skipped_unsupported = 0;
    let mut failed = false;

    for id in targets {
        let display = agent_display(id);
        match scan_agent(id) {
            Status::AlreadyInstalled => match install_agent(id) {
                Ok(msg) => {
                    println!("  + {:<18}  {}", display, once(&mut seen, display, msg));
                    refreshed += 1;
                }
                Err(e) => {
                    eprintln!("  ! {}  refresh failed: {}", display, e);
                    failed = true;
                }
            },
            Status::Unsupported { .. } => {
                skipped_unsupported += 1;
            }
            Status::NotInstalled | Status::NotDetected => {
                // Don't touch: user hasn't opted in for this agent.
                skipped_not_present += 1;
            }
        }
    }
    println!();
    println!(
        "  {} refreshed, {} skipped (not installed), {} skipped (unsupported)",
        refreshed, skipped_not_present, skipped_unsupported
    );
    if refreshed == 0 && skipped_not_present > 0 {
        println!();
        println!(
            "No output-saver blocks were installed to refresh. Run \
             `trs output-saver --install` to add the block."
        );
    }
    if failed {
        std::process::exit(1);
    }
}

fn run_remove(targets: &[&str]) {
    println!("trs output-saver: remove\n");
    let mut removed = 0;
    let mut skipped = 0;
    let mut failed = false;
    for id in targets {
        let display = agent_display(id);
        // Skip unsupported agents quietly — nothing to remove means no
        // failure. Only report real I/O errors via the Err arm.
        if let Status::Unsupported { reason } = scan_agent(id) {
            println!("  ~ {:<18}  skipped ({})", display, reason);
            skipped += 1;
            continue;
        }
        match remove_agent(id) {
            Ok(msg) => {
                println!("  + {:<18}  {}", display, msg);
                removed += 1;
            }
            Err(e) => {
                eprintln!("  ! {}  remove failed: {}", display, e);
                failed = true;
            }
        }
    }
    println!();
    println!("  {} removed, {} skipped", removed, skipped);
    if failed {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::once;

    #[test]
    fn a_shared_file_is_named_once() {
        let mut seen = Vec::new();
        let msg = || "wrote ~/.gemini/trs.md".to_string();
        assert_eq!(once(&mut seen, "Gemini CLI", msg()), msg());
        assert_eq!(
            once(&mut seen, "Antigravity IDE", msg()),
            "same file as Gemini CLI"
        );
        assert_eq!(
            once(&mut seen, "Codex", "updated ~/.codex/AGENTS.md".into()),
            "updated ~/.codex/AGENTS.md"
        );
    }
}
