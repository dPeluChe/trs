#![allow(
    clippy::redundant_closure,
    clippy::manual_pattern_char_comparison,
    clippy::unnecessary_owned_empty_strings,
    clippy::useless_format,
    clippy::collapsible_if,
    clippy::result_large_err,
    clippy::type_complexity,
    clippy::double_ended_iterator_last,
    clippy::len_zero,
    clippy::match_like_matches_macro,
    clippy::manual_strip,
    clippy::manual_is_multiple_of,
    clippy::derivable_impls,
    clippy::if_same_then_else,
    clippy::unnecessary_map_or,
    clippy::needless_range_loop,
    clippy::print_with_newline,
    clippy::ptr_arg,
    clippy::get_first
)]
use clap::Parser;

mod agent_home;
mod ai_tool;
mod anchor_guard;
mod audit_docs;
mod audit_docs_detect;
mod audit_docs_report;
mod audit_docs_symbols;
mod audit_docs_volatile;
mod benchmark;
mod classifier;
mod classifier_args;
mod classifier_exec;
mod classifier_transfer;
mod cli;
mod codex;
mod codex_sandbox;
mod command_category;
mod command_registry;
mod command_verbatim;
mod commands;
pub(crate) mod config;
mod context_load;
mod context_usage;
mod cursor_sandbox;
mod debug_info;
mod diff;
mod discover;
mod doctor;
mod doctor_checks;
mod doctor_context;
mod doctor_hooks;
mod exec;
mod exec_pipeline;
mod exec_verdict;
mod help;
mod help_text;
mod help_text_more;
mod ingest;
mod main_args;
use main_args::{is_closed_pipe_panic, is_external_fast_path, CLOSED_PIPE_EXIT};
mod hook_json;
mod init;
mod init_collision;
mod init_install;
mod init_install_plugins;
mod init_install_rules;
mod init_show;
mod init_templates;
mod init_templates_plugins;
mod init_vibe;
mod main_ingest;
mod output_saver;
mod output_saver_core;
mod output_saver_write;
mod parse_out;
mod passthrough_cut;
mod path_display;
mod pointer_recall;
mod process;
mod prompt;
mod read_log;
mod redact;
mod repeat_output;
mod report;
mod rerun_rate;
mod rewrite;
mod rewrite_decide;
mod rewrite_gate;
mod rewrite_guard;
mod rewrite_hook_skip;
mod rewrite_paths;
mod rewrite_perm_codex;
mod rewrite_perm_cursor;
mod rewrite_perm_devin;
mod rewrite_perm_droid;
mod rewrite_perm_gemini;
mod rewrite_permissions;
mod rewrite_pipe_status;
mod rewrite_rules;
mod router;
mod safe_folds;
mod sandbox_grant;
mod schema;
mod sentinel;
mod shell_lex;
mod tee_output;
mod text_child;
mod text_util;
pub(crate) mod tracker;
mod uninstall;
mod uninstall_scrub;
mod update_check;
mod upgrade;

pub use cli::{Cli, OutputFormat};
pub use commands::{Commands, ParseCommands, TestRunner};

use classifier::preprocess_tail_args;
use classifier_exec::execute_and_parse;
#[cfg(unix)]
mod child_output;
mod fast_find;
#[cfg(unix)]
mod fd_mode;
mod file_reads;
#[cfg(unix)]
mod forward_signal;
mod fs_atomic;
use router::{CommandContext, Router};

fn main() {
    #[cfg(unix)]
    fd_mode::make_std_pipes_blocking();
    // Rust ignores SIGPIPE, so a closed reader turns `print!` into a panic.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let msg = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or("");
        if is_closed_pipe_panic(msg) {
            std::process::exit(CLOSED_PIPE_EXIT);
        }
        default_hook(info);
    }));

    // Run the real work on a worker thread with a generous stack. The binary's
    // default main-thread stack on Windows is ~1 MB (MSVC linker default); the
    // test-output parser can use 1-2 MB on some inputs, overflowing it there
    // (exit 0xC00000FD) while Unix's ~8 MB default is fine — issue #58. 16 MB
    // matches Unix headroom and is negligible to reserve.
    let worker = std::thread::Builder::new()
        .name("trs-main".to_string())
        .stack_size(16 * 1024 * 1024)
        .spawn(run)
        .expect("failed to spawn trs worker thread");
    // `run` calls std::process::exit on most paths (those exit directly). A
    // normal return means success; a panic already printed its message.
    match worker.join() {
        Ok(()) => {}
        Err(_) => std::process::exit(101),
    }
}

/// Clap exits on its own, before `--json` is known, so look for the flag here.
/// `--help` and `--version` are not failures and keep clap's text.
fn parse_cli(args: &[String]) -> Cli {
    Cli::try_parse_from(args).unwrap_or_else(|e| {
        let flags = args.iter().take_while(|arg| *arg != "--");
        if e.use_stderr() && flags.into_iter().any(|arg| arg == "--json") {
            let message = e.to_string();
            crate::exec_verdict::exit_with_error(OutputFormat::Json, message.trim(), e.exit_code())
        }
        if e.kind() == clap::error::ErrorKind::DisplayVersion {
            let _ = e.print();
            crate::update_check::print_notice();
            std::process::exit(0)
        }
        e.exit()
    })
}

/// Run the command as typed: trs can't read such arguments, so it stays out.
fn run_unparsed() -> ! {
    use crate::classifier_args::{trs_flag, Flag};
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let flags: Vec<_> = args
        .iter()
        .map_while(|a| a.to_str().and_then(trs_flag))
        .collect();
    let format = crate::exec_verdict::format_of(flags.contains(&Flag::Format(OutputFormat::Json)));
    let Some((program, args)) = args[flags.len()..].split_first() else {
        std::process::exit(2)
    };
    let name = program.to_string_lossy();
    if main_args::is_trs_subcommand(&name) {
        let message = format!("trs {name}: an argument is not valid UTF-8");
        crate::exec_verdict::exit_with_error(format, &message, 2)
    }
    let mut command = crate::classifier::build_command(program, args);
    let ran = if format == OutputFormat::Json {
        command.output().map(|out| text_child::finish(&name, &out))
    } else {
        command.status()
    };
    match ran {
        Ok(status) => std::process::exit(crate::process::exit_code_of(&status)),
        Err(e) => crate::exec_verdict::exit_on_spawn_failure(format, &name, &e),
    }
}

fn run_external(args: &[String], mut ctx: CommandContext) {
    let (cmd_args, format, stats) = classifier_args::split_format_flags(args);
    ctx.format = format.unwrap_or(ctx.format);
    ctx.stats |= stats;
    let Some((cmd, rest)) = cmd_args.split_first() else {
        return;
    };
    if let Some(find_args) = fast_find::gitignore_args(cmd, rest) {
        Router::report(fast_find::run(&find_args, &ctx), ctx.format);
        return;
    }
    execute_and_parse(cmd, rest, &ctx);
}

fn run() {
    // `env::args` panics on non-UTF-8, which is a legal file name.
    let Ok(args) = std::env::args_os()
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<String>, _>>()
    else {
        run_unparsed();
    };

    // Fast path: bypass clap for external commands (saves ~2-4ms)
    if args.len() >= 2 && is_external_fast_path(&args) {
        run_external(&args[1..], CommandContext::default_compact());
        return;
    }

    // Preprocess arguments to handle tail -N shorthand (e.g., -5 for last 5 lines)
    let processed_args = preprocess_tail_args(&args);

    let cli = parse_cli(&processed_args);

    // Create command context from global CLI options
    let ctx = CommandContext::from_cli(&cli);

    if let Some(command) = cli.command.as_ref() {
        if text_child::wraps(command, ctx.format) {
            text_child::run_wrapped(command, ctx.format);
        }
    }

    // Create router and execute the command
    let router = Router::new();

    match &cli.command {
        Some(Commands::Rewrite {
            caller,
            segments,
            json,
        }) => {
            rewrite::run_rewrite(caller.as_deref(), *segments, *json);
        }
        Some(Commands::Discover { all, since }) => {
            discover::run_discover(*all, *since);
        }
        Some(Commands::Init {
            tool,
            global,
            show,
            all,
            replace,
            force,
            dry_run,
        }) => {
            let opts = init::InstallOpts {
                global: *global,
                replace: *replace,
                force: *force,
                dry_run: *dry_run,
            };
            if *show {
                init_show::show_status();
            } else if *all {
                init::install_all(opts);
            } else if let Some(tool_name) = tool {
                match init::AiTool::from_str(tool_name) {
                    Some(t) => {
                        if init::install_hook(&t, opts, false) == init_install::Outcome::Failed {
                            std::process::exit(1);
                        }
                        init::install_finished(opts);
                    }
                    None => {
                        eprintln!(
                            "Unknown tool: '{}'. Supported: {}",
                            tool_name,
                            init::AiTool::all_names()
                        );
                        std::process::exit(2);
                    }
                }
            } else {
                // No args: show current status + usage hint combined.
                init_show::show_status_and_usage();
            }
        }
        Some(Commands::Uninstall {
            tool,
            all,
            output_saver,
            dry_run,
            yes,
        }) => {
            let opts = uninstall::UninstallOpts {
                all: *all,
                output_saver: *output_saver,
                dry_run: *dry_run,
                yes: *yes,
            };
            uninstall::run_uninstall(tool.as_deref(), opts);
        }
        Some(Commands::Doctor {
            json,
            context,
            days,
        }) => {
            if *context {
                doctor_context::run(*days, *json);
                std::process::exit(0);
            }
            let checks = doctor::run_checks();
            if *json {
                doctor::print_report_json(&checks);
            } else {
                doctor::print_report(&checks);
            }
            let has_fail = checks.iter().any(|c| c.status == doctor::CheckStatus::Fail);
            if has_fail {
                std::process::exit(1);
            }
        }
        Some(Commands::OutputSaver(commands::OutputSaverArgs {
            tool,
            install,
            remove,
            print,
            refresh,
            verify,
        })) => {
            output_saver::run(
                tool.as_deref(),
                *install,
                *remove,
                *print,
                *refresh,
                *verify,
            );
        }
        Some(Commands::Upgrade {
            check,
            yes,
            binary_only,
        }) => {
            upgrade::run_upgrade(*check, *yes, *binary_only);
        }
        Some(Commands::Report { kind }) => match kind {
            crate::commands::ReportKind::Coverage {
                days,
                output,
                submit,
            } => report::run_coverage(*days, output.as_deref(), *submit),
            crate::commands::ReportKind::Bug {
                summary,
                output,
                submit,
            } => report::run_bug(summary.as_deref(), output.as_deref(), *submit),
        },
        Some(Commands::DebugInfo { output }) => {
            debug_info::run(output.as_deref());
        }
        Some(Commands::AuditDocs { path }) => {
            audit_docs::run_audit_docs(std::path::Path::new(path));
        }
        Some(Commands::Benchmark {
            command,
            args,
            repeat,
            json,
        }) => {
            benchmark::run_benchmark(command, args, *repeat, *json);
        }
        Some(Commands::Diff {
            command,
            args,
            json,
        }) => {
            diff::run_diff(command, args, *json);
        }
        Some(cmd @ Commands::Ingest(..)) => main_ingest::run(cmd, &ctx),
        Some(Commands::History {
            prune,
            older_than,
            dry_run,
        }) => {
            if !*prune {
                // Without --prune the command currently has nothing to
                // do — viewing history is still `trs stats --history`.
                // Print a hint instead of failing silently.
                eprintln!("trs history: use --prune to delete old monthly archives.");
                eprintln!("  Example: trs history --prune --older-than 90");
                eprintln!("  View history: trs stats --history");
                return;
            }
            let (count, freed) = tracker::prune_archives(*older_than, *dry_run);
            let verb = if *dry_run { "would remove" } else { "removed" };
            if count == 0 {
                println!("trs history: no archives older than {} days.", older_than);
            } else {
                println!(
                    "trs history: {} {} archive{} ({} freed).",
                    verb,
                    count,
                    if count == 1 { "" } else { "s" },
                    tracker::format_bytes_human(freed as usize)
                );
            }
        }
        Some(Commands::Stats(commands::StatsArgs {
            history,
            project,
            json,
            by_agent,
            by_category,
            by_command,
            reads,
            coverage,
            days,
            limit,
        })) => {
            use router::handlers::stats::{handle_stats, StatsInput};
            let input = StatsInput {
                history: *history,
                project: *project,
                json: *json,
                by_agent: *by_agent,
                by_category: *by_category,
                reads: *reads,
                by_command: *by_command,
                coverage: *coverage,
                days: *days,
                limit: *limit,
            };
            handle_stats(&input);
        }
        Some(Commands::Raw { args }) => {
            // Execute command without filtering but track usage
            let start = std::time::Instant::now();
            let cmd = &args[0];
            let cmd_args = &args[1..];
            let output = crate::classifier::build_command(cmd, cmd_args).output();
            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    print!("{}", stdout);
                    if !stderr.is_empty() {
                        eprint!("{}", stderr);
                    }
                    let total = stdout.len() + stderr.len();
                    let full_cmd = args.join(" ");
                    let ms = start.elapsed().as_millis() as u64;
                    crate::tracker::log_execution(&full_cmd, total, total, ms);
                    std::process::exit(crate::process::exit_code_of(&out.status));
                }
                Err(e) => crate::exec_verdict::exit_on_spawn_failure(ctx.format, cmd, &e),
            }
        }
        Some(
            Commands::Parse { .. }
            | Commands::Search { .. }
            | Commands::Replace { .. }
            | Commands::Run { .. }
            | Commands::Tail { .. }
            | Commands::Clean(..)
            | Commands::Trim { .. }
            | Commands::Html2md { .. }
            | Commands::Txt2md { .. }
            | Commands::IsClean { .. }
            | Commands::Read { .. }
            | Commands::Json { .. }
            | Commands::Err { .. },
        ) => {
            router.execute_and_print(cli.command.as_ref().unwrap(), &ctx);
        }
        Some(Commands::External(ext_args)) => {
            run_external(ext_args, ctx);
        }
        None => {
            use std::io::{self, IsTerminal, Read};

            // If stdin is a terminal (no pipe), show help instead of blocking
            if io::stdin().is_terminal() {
                Cli::parse_from(["trs", "--help"]);
                return;
            }

            // Read from stdin when piped
            let mut buffer = Vec::new();
            if let Err(e) = io::stdin().read_to_end(&mut buffer) {
                let message = format!("Error reading from stdin: {e}");
                crate::exec_verdict::exit_with_error(ctx.format, &message, 1)
            }

            let input = String::from_utf8_lossy(&buffer);

            match router.process_stdin(&input, &ctx) {
                Ok(output) => print!("{}", output),
                Err(e) => crate::exec_verdict::exit_with_error(
                    ctx.format,
                    &e.to_string(),
                    e.exit_code().unwrap_or(1),
                ),
            }
        }
    }
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
