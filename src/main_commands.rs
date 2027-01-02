//! The commands whose work is a few calls in order, kept out of `main.rs`.

use std::io::{IsTerminal, Read};

use clap::Parser;

use crate::init::{AiTool, InstallOpts};
use crate::router::{CommandContext, Router};
use crate::{doctor, init, init_install, init_show, tracker};

pub(crate) fn init(tool: Option<&str>, show: bool, all: bool, opts: InstallOpts) {
    if show {
        init_show::show_status();
    } else if all {
        if !init::install_all(opts) {
            std::process::exit(1);
        }
    } else if let Some(name) = tool {
        let Some(tool) = AiTool::from_str(name) else {
            eprintln!("Unknown tool: '{name}'. Supported: {}", AiTool::all_names());
            std::process::exit(2);
        };
        if init::install_hook(&tool, opts, false) == init_install::Outcome::Failed {
            std::process::exit(1);
        }
        init::install_finished(opts);
    } else {
        // No args: show current status + usage hint combined.
        init_show::show_status_and_usage();
    }
}

pub(crate) fn doctor(json: bool, context: bool, days: u64) {
    if context {
        crate::doctor_context::run(days, json);
        std::process::exit(0);
    }
    let checks = doctor::run_checks();
    if json {
        doctor::print_report_json(&checks);
    } else {
        doctor::print_report(&checks);
    }
    if checks.iter().any(|c| c.status == doctor::CheckStatus::Fail) {
        std::process::exit(1);
    }
}

pub(crate) fn history(prune: bool, older_than: u64, dry_run: bool) {
    if !prune {
        // Nothing to do without --prune: say so instead of failing silently.
        eprintln!("trs history: use --prune to delete old monthly archives.");
        eprintln!("  Example: trs history --prune --older-than 90");
        eprintln!("  View history: trs stats --history");
        return;
    }
    let (count, freed) = tracker::prune_archives(older_than, dry_run);
    if count == 0 {
        println!("trs history: no archives older than {older_than} days.");
        return;
    }
    println!(
        "trs history: {} {} archive{} ({} freed).",
        if dry_run { "would remove" } else { "removed" },
        count,
        if count == 1 { "" } else { "s" },
        tracker::format_bytes_human(freed as usize)
    );
}

/// Run the command without filtering, but track its use.
pub(crate) fn raw(args: &[String], ctx: &CommandContext) {
    let start = std::time::Instant::now();
    let (cmd, cmd_args) = (&args[0], &args[1..]);
    match crate::classifier::build_command(cmd, cmd_args).output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            print!("{stdout}");
            if !stderr.is_empty() {
                eprint!("{stderr}");
            }
            let total = stdout.len() + stderr.len();
            let ms = start.elapsed().as_millis() as u64;
            tracker::log_execution(&crate::redact::masked_cmd(cmd, cmd_args), total, total, ms);
            std::process::exit(crate::process::exit_code_of(&out.status));
        }
        Err(e) => crate::exec_verdict::exit_on_spawn_failure(ctx.format, cmd, &e),
    }
}

/// `trs` with no command: compact what is piped in, or show the help.
pub(crate) fn stdin(router: &Router, ctx: &CommandContext) {
    if std::io::stdin().is_terminal() {
        crate::Cli::parse_from(["trs", "--help"]);
        return;
    }
    let mut buffer = Vec::new();
    if let Err(e) = std::io::stdin().read_to_end(&mut buffer) {
        let message = format!("Error reading from stdin: {e}");
        crate::exec_verdict::exit_with_error(ctx.format, &message, 1)
    }
    match router.process_stdin(&String::from_utf8_lossy(&buffer), ctx) {
        Ok(output) => print!("{output}"),
        Err(e) => crate::exec_verdict::exit_with_error(
            ctx.format,
            &e.to_string(),
            e.exit_code().unwrap_or(1),
        ),
    }
}
