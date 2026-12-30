//! Spawns an external command and hands its captured output to the
//! `exec_pipeline` stages that decide what trs prints.

use std::io::Write;

use crate::classifier::{build_command, classify_command, keep_ratio};
use crate::exec_pipeline::Pipeline;
use crate::exec_verdict::exit_on_spawn_failure;
use crate::router::CommandContext;

/// Execute an external command, optionally pipe through a parser, and print output.
pub(crate) fn execute_and_parse(cmd: &str, args: &[String], ctx: &CommandContext) {
    use std::process::Stdio;

    let start = std::time::Instant::now();

    // Execute the command. build_command routes through the platform shell on
    // Windows so .cmd/.bat shims, .ps1 scripts, and builtins resolve (issue #53).
    // stdin must be inherited: `Command::output()` defaults it to null, which
    // silently starves anything reading stdin — a heredoc (`python3 - <<EOF`)
    // would see EOF, run nothing, and still exit 0.
    let child = build_command(cmd, args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    #[cfg(unix)]
    let output = child.and_then(crate::forward_signal::wait_with_output);
    #[cfg(not(unix))]
    let output = child.and_then(std::process::Child::wait_with_output);
    let output = match output {
        Ok(o) => o,
        Err(e) => exit_on_spawn_failure(ctx.format, cmd, &e),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut p = Pipeline::new(cmd, args, ctx, &stdout, &stderr, &output.status, start);
    // Publish the real exit status so summarizing parsers can state the
    // verdict as fact instead of inferring it from text.
    crate::router::handlers::common::set_child_exit(p.code());
    if p.repeated() {
        return;
    }

    // Everything below routes by the program's name (`/usr/bin/git`, `./mvnw`)
    // and its real subcommand (`git -C dir push`); only the spawn needs `cmd`.
    let name = crate::text_util::cmd_basename(cmd);
    let sub = crate::classifier_args::subcommand(name, args);
    let subcmd = sub.as_str();

    if name == "git" && matches!(subcmd, "push" | "pull" | "fetch") {
        p.git_transfer(subcmd);
    }

    let parser = classify_command(cmd, args);
    // Bytes that are not UTF-8 (`git show HEAD:latin1.txt`) would come out as
    // replacement characters; with no parser to feed, print them as they are.
    if parser.is_none() && !p.wants_format() && std::str::from_utf8(&output.stdout).is_err() {
        let _ = std::io::stdout().write_all(&output.stdout);
        let _ = std::io::stderr().write_all(&output.stderr);
        p.done(output.stdout.len());
        return;
    }
    let input = p.parser_input(name);
    // A table format with no table for this command: its lines are the rows,
    // unfolded, since every row is data.
    let line_rows = ctx.format.is_table() && !parser.as_ref().is_some_and(|p| p.has_table());
    // Min input guard: skip parsing entirely for tiny outputs. Verbatim
    // commands take the same exit at every size: their spacing is the data.
    // So does a requested machine format (`--json`, `--porcelain`).
    let min_input = crate::config::config().limits.min_input_chars;
    if line_rows
        || (input.len() < min_input && !p.wants_format())
        || crate::command_registry::is_verbatim_invocation(name, &args.join(" "))
        || crate::classifier_args::has_structured_output_flag(args)
    {
        p.as_is(&input);
        return;
    }

    let out_bytes = match parser {
        // Ratio gate: a parser estimated to save under 10% is not worth its
        // CPU; generic compression instead.
        Some(_) if keep_ratio(name, subcmd) > 0.90 && !p.wants_format() => p.generic(&input),
        Some(parser) => p.parsed(parser, &input),
        None => p.generic(&input),
    };
    p.done(out_bytes);
}
