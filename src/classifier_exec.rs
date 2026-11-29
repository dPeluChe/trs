//! External command execution and tee output saving.
//!
//! Handles the execute -> parse -> format pipeline for external commands
//! and saves full output on failure for recovery.

use crate::classifier::{build_command, classify_command, full_cmd, keep_ratio};
use crate::exec_pipeline::Pipeline;
use crate::exec_verdict::{exit_on_spawn_failure, JsonRun};
use crate::process::exit_code_of;
use crate::router::CommandContext;
pub(crate) use crate::tee_output::save_tee_output;

/// Execute an external command, optionally pipe through a parser, and print output.
pub(crate) fn execute_and_parse(cmd: &str, args: &[String], ctx: &CommandContext) {
    use std::process::Stdio;

    let start = std::time::Instant::now();

    // Execute the command. build_command routes through the platform shell on
    // Windows so .cmd/.bat shims, .ps1 scripts, and builtins resolve (issue #53).
    // stdin must be inherited: `Command::output()` defaults it to null, which
    // silently starves anything reading stdin — a heredoc (`python3 - <<EOF`)
    // would see EOF, run nothing, and still exit 0.
    let output = match build_command(cmd, args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(o) => o,
        Err(e) => exit_on_spawn_failure(ctx.format, cmd, &e),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let in_bytes = stdout.len() + stderr.len();

    // Publish the real exit status so summarizing parsers can state the
    // verdict as fact instead of inferring it from text.
    let code = exit_code_of(&output.status);
    crate::router::handlers::common::set_child_exit(code);

    let mut json_run = matches!(ctx.format, crate::OutputFormat::Json).then(|| JsonRun {
        fcmd: full_cmd(cmd, args),
        stdout: &stdout,
        stderr: &stderr,
        unread_stderr: "",
        code,
        in_bytes,
        start,
        status: &output.status,
    });

    // Everything below routes by the program's name (`/usr/bin/git`, `./mvnw`)
    // and its real subcommand (`git -C dir push`); only the spawn needs `cmd`.
    let name = crate::text_util::cmd_basename(cmd);
    let sub = crate::classifier_args::subcommand(name, args);
    let subcmd = sub.as_str();

    let p = Pipeline {
        cmd,
        args,
        ctx,
        status: &output.status,
        stdout: &stdout,
        stderr: &stderr,
        code,
        in_bytes,
        start,
        wants_format: matches!(
            ctx.format,
            crate::OutputFormat::Json
                | crate::OutputFormat::Csv
                | crate::OutputFormat::Tsv
                | crate::OutputFormat::Agent
        ),
    };

    // Git push/pull/fetch: output goes to stderr, compact it inline
    if name == "git" && matches!(subcmd, "push" | "pull" | "fetch") {
        let combined = format!("{}{}", stdout, stderr);
        let compact = crate::classifier_transfer::compact_git_transfer(&combined, subcmd);
        if let Some(run) = &json_run {
            run.finish(&compact, false);
        }
        p.done(p.print_as_is(&compact));
        std::process::exit(code);
    }

    let input = p.parser_input(name, &mut json_run);
    let parser = classify_command(cmd, args);
    // A table format with no table for this command: its lines are the rows,
    // unfolded, since every row is data.
    let line_rows = ctx.format.is_table() && !parser.as_ref().is_some_and(|p| p.has_table());
    // Min input guard: skip parsing entirely for tiny outputs. Verbatim
    // commands take the same exit at every size: their spacing is the data.
    // So does a requested machine format (`--json`, `--porcelain`).
    let min_input = crate::config::config().limits.min_input_chars;
    if line_rows
        || (input.len() < min_input && !p.wants_format)
        || crate::command_registry::is_verbatim_invocation(name, &args.join(" "))
        || crate::classifier_args::has_structured_output_flag(args)
    {
        if let Some(run) = &json_run {
            run.finish(&input, false);
        }
        p.done(p.print_as_is(&input));
        return;
    }

    let out_bytes = match parser {
        // Ratio gate: a parser estimated to save under 10% is not worth its
        // CPU; generic compression instead.
        Some(_) if keep_ratio(name, subcmd) > 0.90 && !p.wants_format => p.generic(&input, None),
        Some(parser) => p.parsed(parser, &input, json_run.as_ref()),
        None => p.generic(&input, json_run.as_ref()),
    };
    p.done(out_bytes);
}

pub(crate) fn track(
    cmd: &str,
    in_bytes: usize,
    out_bytes: usize,
    start: std::time::Instant,
    status: &std::process::ExitStatus,
) {
    let ms = start.elapsed().as_millis() as u64;
    crate::tracker::log_run(cmd, in_bytes, out_bytes, ms, status.success());
}

/// Generic compression for commands without a dedicated parser.
/// Collapses consecutive whitespace in tabular output, strips ANSI codes,
/// removes carriage returns (progress bars), and collapses blank lines.
pub(crate) fn generic_compress(input: &str) -> String {
    use crate::router::handlers::common::strip_ansi_codes;

    // Whitespace collapsing and folds would change the text inside the values.
    if crate::safe_folds::is_json(input) {
        return input.to_string();
    }

    let cleaned = strip_ansi_codes(input);
    let mut result = String::with_capacity(cleaned.len());
    let mut prev_blank = false;

    for line in cleaned.lines() {
        // Skip carriage-return progress lines
        if line.contains('\r') {
            if let Some(last) = line.rsplit('\r').next() {
                let trimmed = last.trim();
                if !trimmed.is_empty() {
                    result.push_str(trimmed);
                    result.push('\n');
                }
            }
            prev_blank = false;
            continue;
        }

        let trimmed = line.trim_end();

        // Collapse consecutive blank lines
        if trimmed.is_empty() {
            if !prev_blank {
                result.push('\n');
            }
            prev_blank = true;
            continue;
        }
        prev_blank = false;

        // Collapse runs of 2+ spaces to single space (tabular padding)
        let compressed = collapse_whitespace(trimmed);
        result.push_str(&compressed);
        result.push('\n');
    }

    // Trim trailing whitespace
    while result.ends_with('\n') && result.len() > 1 && result[..result.len() - 1].ends_with('\n') {
        result.pop();
    }

    // Repeats fold to `line (xN)`, checked by undoing it; dense lines keep a
    // head and tail and flag the output so the raw is saved.
    let (result, dense_cut) = crate::safe_folds::elide_dense(&result);
    let (result, times_cut) = crate::safe_folds::fold_timestamped(&result);
    let cut = dense_cut || times_cut;
    let result = crate::safe_folds::fold_repeats(&result);

    // Ratio threshold: if compression savings are below the configured minimum,
    // return the original input instead (compression not worth the fidelity loss).
    let min_pct = crate::config::config().limits.min_compression_pct;
    let threshold = input.len() * (100 - min_pct) / 100;
    if result.len() > threshold {
        return input.to_string();
    }
    if cut {
        crate::parse_out::mark_dropped();
    }
    result
}

/// Collapse runs of 2+ whitespace chars to a single space.
fn collapse_whitespace(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut in_spaces = false;
    for ch in s.chars() {
        if ch == ' ' || ch == '\t' {
            if !in_spaces {
                result.push(' ');
                in_spaces = true;
            }
        } else {
            result.push(ch);
            in_spaces = false;
        }
    }
    result
}
