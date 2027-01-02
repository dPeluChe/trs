//! The stages of one external run, from its captured output to what trs
//! prints. `classifier_exec::execute_and_parse` spawns the command and walks
//! them; every stage ends in `Pipeline::done`, which logs and adds the footer.

use crate::commands::ParseCommands;
use crate::exec_verdict::{emit_failure_footer, failure_is_visible, notice, JsonRun};
use crate::router::{CommandContext, Router};
use crate::tee_output::save_tee_output;
use crate::Commands;
use std::borrow::Cow;
use std::cell::Cell;
use std::io::Write;

/// Raw size from which a >=90% cut also saves the raw output and prints its
/// path, for parsers that summarize without saying so. Ones that drop content
/// on purpose call `parse_out::mark_dropped` and get the pointer at any size.
const RECOVERABLE_MIN_BYTES: usize = 16 * 1024;

pub(crate) struct Pipeline<'a> {
    args: &'a [String],
    ctx: &'a CommandContext,
    /// The run's facts; also the `--json` envelope when that format is asked.
    run: JsonRun<'a>,
    /// Both streams were printed uncut: a failure needs no path to them.
    shown_whole: Cell<bool>,
}

/// The captured output in a file only this user can read, gone when dropped:
/// the temp folder is shared on Linux, and the output may hold secrets.
fn parser_input(text: &str) -> std::io::Result<tempfile::TempPath> {
    let mut file = tempfile::Builder::new().prefix("trs_pipe_").tempfile()?;
    file.write_all(text.as_bytes())?;
    Ok(file.into_temp_path())
}

impl<'a> Pipeline<'a> {
    pub(crate) fn new(
        cmd: &str,
        args: &'a [String],
        ctx: &'a CommandContext,
        stdout: &'a str,
        stderr: &'a str,
        status: &'a std::process::ExitStatus,
        start: std::time::Instant,
    ) -> Self {
        let run = JsonRun {
            fcmd: crate::classifier::full_cmd(cmd, args),
            stdout,
            stderr,
            unread_stderr: "",
            code: crate::process::exit_code_of(status),
            in_bytes: stdout.len() + stderr.len(),
            start,
            status,
        };
        Self {
            args,
            ctx,
            run,
            shown_whole: Cell::new(false),
        }
    }

    pub(crate) fn code(&self) -> i32 {
        self.run.code
    }

    /// An explicit machine format (`--json`, `--csv`, ...) is an answer the
    /// caller asked for, however short the output or the parser's result is.
    pub(crate) fn wants_format(&self) -> bool {
        use crate::OutputFormat::*;
        matches!(self.ctx.format, Json | Csv | Tsv | Agent)
    }

    /// Under `--json`, print the envelope and exit; otherwise nothing.
    fn finish(&self, text: &str, cut: bool) {
        if matches!(self.ctx.format, crate::OutputFormat::Json) {
            self.run.finish(text, cut);
        }
    }

    /// Every exit: log the run, then the failure footer if it failed.
    pub(crate) fn done(&self, out_bytes: usize) {
        let r = &self.run;
        track(&r.fcmd, r.in_bytes, out_bytes, r.start, r.status);
        if !r.status.success() {
            let raw = match self.shown_whole.get() {
                true => None,
                false => self.save_raw(),
            };
            emit_failure_footer(self.ctx.format, r.code, raw.as_deref());
        }
    }

    /// Output identical to one already shown in this agent context: one line
    /// instead, and the run ends. Only the default format; a machine format
    /// is an answer the caller asked for.
    pub(crate) fn repeated(&self) -> bool {
        let r = &self.run;
        if !matches!(self.ctx.format, crate::OutputFormat::Compact) {
            return false;
        }
        let Some(e) = crate::repeat_output::earlier_copy(&r.fcmd, r.stdout, r.stderr, r.code)
        else {
            return false;
        };
        // A failure's footer already carries the path.
        let saved = r.status.success().then(|| e.full_text(|| self.save_raw()));
        let line = crate::repeat_output::marker(e.at, saved.flatten().as_deref());
        print!("{line}");
        self.done(line.len());
        true
    }

    /// Prints `text` unchanged and ends the run.
    pub(crate) fn as_is(&self, text: &str) {
        self.finish(text, false);
        self.done(self.print_as_is(text));
    }

    /// Git push/pull/fetch report on stderr; both streams compact inline.
    pub(crate) fn git_transfer(&self, subcmd: &str) -> ! {
        let combined = format!("{}{}", self.run.stdout, self.run.stderr);
        self.as_is(&crate::classifier_transfer::compact_git_transfer(
            &combined,
            subcmd,
            !self.run.status.success(),
        ));
        std::process::exit(self.run.code);
    }

    /// Output with no table of its own, as a one-column table under `--csv`
    /// and `--tsv`, so a table format always prints a table. Returns bytes.
    fn print_as_is(&self, text: &str) -> usize {
        let printed: Cow<'_, str> = if self.ctx.format.is_table() {
            crate::router::handlers::common::line_table(self.ctx.format, text).into()
        } else {
            text.into()
        };
        print!("{printed}");
        self.note_whole(text);
        printed.len()
    }

    /// `text` was printed as it came. When it holds both streams a failure
    /// drops the path, except a long one: an agent cuts that output itself.
    fn note_whole(&self, text: &str) {
        let whole = text.len() == self.run.in_bytes && text.len() < RECOVERABLE_MIN_BYTES;
        self.shown_whole.set(whole);
    }

    /// What the parser reads. Build tools and linters write their errors to
    /// stderr, so those streams are merged (policy in the command registry);
    /// for the rest stderr passes through aside, or into the JSON envelope.
    pub(crate) fn parser_input(&mut self, name: &str) -> Cow<'a, str> {
        let (stdout, stderr) = (self.run.stdout, self.run.stderr);
        let (owner, owner_sub) = crate::classifier_args::stderr_owner(name, self.args);
        if crate::command_registry::combine_stderr(&owner, &owner_sub) && !stderr.is_empty() {
            return format!("{stdout}{stderr}").into();
        }
        match self.ctx.format {
            crate::OutputFormat::Json => self.run.unread_stderr = stderr,
            _ => eprint!("{stderr}"),
        }
        stdout.into()
    }

    /// No parser, or one estimated to save under 10%: whitespace and ANSI only.
    pub(crate) fn generic(&self, input: &str) -> usize {
        let compressed = generic_compress(input);
        // take_dropped clears the flag; outside --json the pointer below needs it.
        if matches!(self.ctx.format, crate::OutputFormat::Json) {
            self.run
                .finish(&compressed, crate::parse_out::take_dropped());
        }
        print!("{}", compressed);
        if compressed == input {
            self.note_whole(input);
        }
        let pointer = if crate::parse_out::take_dropped() && self.run.status.success() {
            self.print_raw_path()
        } else {
            0
        };
        compressed.len() + pointer
    }

    /// Tier 1 the parser, tier 2 the raw when the parse is no better, tier 3
    /// a head/tail cut when the parser failed.
    pub(crate) fn parsed(&self, parser: ParseCommands, input: &str) -> usize {
        match self.run_parser(parser, input) {
            Some(parsed) => self.pick(input, &parsed),
            // A table holds every row, so a failed parse is not cut either.
            None if self.ctx.format.is_table() => self.print_as_is(input),
            None => self.passthrough(input),
        }
    }

    /// The parser's output, captured (not streamed) so it can be measured;
    /// None when it errored or panicked.
    fn run_parser(&self, parser: ParseCommands, input: &str) -> Option<String> {
        let router = Router::new();
        let file = parser_input(input).ok()?;
        let parse_cmd = Commands::Parse {
            parser: parser.with_file(file.to_path_buf()),
        };
        let mut ok = false;
        let parsed = crate::parse_out::capture(|| {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                router.route(&parse_cmd, self.ctx)
            }));
            ok = matches!(result, Ok(Ok(())));
        });
        ok.then_some(parsed)
    }

    fn pick(&self, input: &str, parsed: &str) -> usize {
        // A summary that dropped most of a large output must say where the
        // rest is, or the only way back is re-running the command.
        let dropped = crate::parse_out::take_dropped();
        let mostly_cut = input.len() >= RECOVERABLE_MIN_BYTES && parsed.len() * 10 <= input.len();
        let cut = dropped || mostly_cut || crate::anchor_guard::anchors_lost(input, parsed);
        // Nothing is never a summary of something: a parser that misread
        // its input and printed nothing would otherwise "win" on size.
        let parsed_nothing = parsed.trim().is_empty() && !input.trim().is_empty();
        self.finish(if parsed_nothing { input } else { parsed }, cut);
        // Truth guard: parsers infer success from text, so an unrecognized
        // error format can read clean for a non-zero exit. Then the raw is
        // printed so the real error survives. A table claims nothing.
        let ok = self.run.status.success();
        let summary_hides_failure =
            !self.ctx.format.is_table() && !ok && !failure_is_visible(parsed);
        // Never-worse guard: ties go to raw too, the parse saved nothing.
        let smaller = self.wants_format() || parsed.len() < input.len();
        if !smaller || summary_hides_failure || parsed_nothing {
            let shown = self.print_as_is(input);
            // The parser already reported the size of a summary nobody saw.
            if self.ctx.stats {
                eprintln!("  Printed instead: the output as is, {shown} bytes");
            }
            return shown;
        }
        print!("{}", parsed);
        // Failures already get this from the footer.
        let pointer = if ok && cut { self.print_raw_path() } else { 0 };
        parsed.len() + pointer
    }

    fn passthrough(&self, input: &str) -> usize {
        let max = crate::config::config().limits.passthrough_max_chars;
        let Some(mut cut) = crate::passthrough_cut::cut(input, max) else {
            self.finish(input, false);
            print!("{}", input);
            return input.len();
        };
        self.finish(&cut, true);
        let saved = self
            .save_raw()
            .map(|path| format!(", full output: {path}"))
            .unwrap_or_default();
        cut.push_str(&format!(
            "\n[trs:passthrough cut to {} of {} chars{}]",
            max,
            input.len(),
            saved
        ));
        print!("{}", cut);
        cut.len()
    }

    fn save_raw(&self) -> Option<String> {
        save_tee_output(&self.run.fcmd, self.run.stdout, self.run.stderr)
    }

    /// Save the raw output and print where. Returns bytes added.
    fn print_raw_path(&self) -> usize {
        match self.save_raw() {
            Some(path) => {
                let line = format!("[trs] full output: {}\n", path);
                notice(self.ctx.format, &line);
                line.len()
            }
            None => 0,
        }
    }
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
        // `\r\r\n` (a pty over ssh): only a `\r` before text overwrites the line.
        let line = line.trim_end_matches('\r');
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

    if result.trim().is_empty() && !cleaned.trim().is_empty() {
        return input.to_string();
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

/// Collapse runs of 2+ whitespace chars to a single space. The indentation
/// stays: in YAML, Python or a diff it is data.
fn collapse_whitespace(s: &str) -> String {
    let body = s.trim_start_matches([' ', '\t']);
    let mut result = String::with_capacity(s.len());
    result.push_str(&s[..s.len() - body.len()]);
    let mut in_spaces = false;
    for ch in body.chars() {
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

#[cfg(test)]
mod tests {
    use super::{collapse_whitespace, generic_compress, parser_input};

    #[test]
    fn the_file_for_the_parser_is_private_and_does_not_stay() {
        let (one, two) = (parser_input("a").unwrap(), parser_input("b").unwrap());
        assert_eq!(std::fs::read_to_string(&one).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(&two).unwrap(), "b");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&one).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }
        let path = one.to_path_buf();
        drop(one);
        assert!(!path.exists());
    }

    #[test]
    fn a_carriage_return_at_the_end_of_a_line_keeps_the_line() {
        let row = |i: usize| format!("row {i}      value      of      db-7\r\r\n");
        let out = generic_compress(&(0..12).map(row).collect::<String>());
        assert_eq!(out.lines().count(), 12);
        assert!(out.starts_with("row 0 value of db-7\n"), "{out}");
        assert_eq!(
            generic_compress("a  1\r50%\rresult: 1 failed\r"),
            "result: 1 failed\n"
        );
    }

    #[test]
    fn indentation_is_data_and_padding_is_not() {
        assert_eq!(collapse_whitespace("    - a:   1"), "    - a: 1");
        assert_eq!(collapse_whitespace("\t\tx  y"), "\t\tx y");
        assert_eq!(collapse_whitespace("a   b"), "a b");
    }
}
