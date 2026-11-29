//! The stages of one external run, from its captured output to what trs
//! prints. `classifier_exec::execute_and_parse` spawns the command and walks
//! them; every stage ends in `Pipeline::done`, which logs and adds the footer.

use crate::classifier::full_cmd;
use crate::classifier_exec::{generic_compress, track};
use crate::commands::ParseCommands;
use crate::exec_verdict::{emit_failure_footer, failure_is_visible, notice, JsonRun};
use crate::router::{CommandContext, Router};
use crate::tee_output::save_tee_output;
use crate::Commands;
use std::borrow::Cow;

/// Raw size from which a >=90% cut also saves the raw output and prints its
/// path, for parsers that summarize without saying so. Ones that drop content
/// on purpose call `parse_out::mark_dropped` and get the pointer at any size.
const RECOVERABLE_MIN_BYTES: usize = 16 * 1024;

pub(crate) struct Pipeline<'a> {
    pub(crate) cmd: &'a str,
    pub(crate) args: &'a [String],
    pub(crate) ctx: &'a CommandContext,
    pub(crate) status: &'a std::process::ExitStatus,
    pub(crate) stdout: &'a str,
    pub(crate) stderr: &'a str,
    pub(crate) code: i32,
    pub(crate) in_bytes: usize,
    pub(crate) start: std::time::Instant,
    /// An explicit machine format (`--json`, `--csv`, ...) is an answer the
    /// caller asked for, however short the output or the parser's result is.
    pub(crate) wants_format: bool,
}

impl<'a> Pipeline<'a> {
    /// Every exit: log the run, then the failure footer if it failed.
    pub(crate) fn done(&self, out_bytes: usize) {
        let fcmd = full_cmd(self.cmd, self.args);
        track(&fcmd, self.in_bytes, out_bytes, self.start, self.status);
        if !self.status.success() {
            emit_failure_footer(self.ctx.format, self.code, &fcmd, self.stdout, self.stderr);
        }
    }

    /// Output with no table of its own, as a one-column table under `--csv`
    /// and `--tsv`, so a table format always prints a table. Returns bytes.
    pub(crate) fn print_as_is(&self, text: &str) -> usize {
        let printed: Cow<'_, str> = if self.ctx.format.is_table() {
            crate::router::handlers::common::line_table(self.ctx.format, text).into()
        } else {
            text.into()
        };
        print!("{printed}");
        printed.len()
    }

    /// What the parser reads. Build tools and linters write their errors to
    /// stderr, so those streams are merged (policy in the command registry);
    /// for the rest stderr passes through aside, or into the JSON envelope.
    pub(crate) fn parser_input(&self, name: &str, json: &mut Option<JsonRun<'a>>) -> Cow<'a, str> {
        let (owner, owner_sub) = crate::classifier_args::stderr_owner(name, self.args);
        if crate::command_registry::combine_stderr(&owner, &owner_sub) && !self.stderr.is_empty() {
            return format!("{}{}", self.stdout, self.stderr).into();
        }
        match json {
            Some(run) => run.unread_stderr = self.stderr,
            None => eprint!("{}", self.stderr),
        }
        self.stdout.into()
    }

    /// No parser, or one estimated to save under 10%: whitespace and ANSI only.
    pub(crate) fn generic(&self, input: &str, json: Option<&JsonRun>) -> usize {
        let compressed = generic_compress(input);
        if let Some(run) = json {
            run.finish(&compressed, crate::parse_out::take_dropped());
        }
        print!("{}", compressed);
        let pointer = if crate::parse_out::take_dropped() && self.status.success() {
            self.print_raw_path()
        } else {
            0
        };
        compressed.len() + pointer
    }

    /// Tier 1 the parser, tier 2 the raw when the parse is no better, tier 3
    /// a head/tail cut when the parser failed.
    pub(crate) fn parsed(
        &self,
        parser: ParseCommands,
        input: &str,
        json: Option<&JsonRun>,
    ) -> usize {
        match self.run_parser(parser, input) {
            Some(parsed) => self.pick(input, &parsed, json),
            // A table holds every row, so a failed parse is not cut either.
            None if self.ctx.format.is_table() => self.print_as_is(input),
            None => self.passthrough(input, json),
        }
    }

    /// The parser's output, captured (not streamed) so it can be measured;
    /// None when it errored or panicked.
    fn run_parser(&self, parser: ParseCommands, input: &str) -> Option<String> {
        let router = Router::new();
        let tmpfile = std::env::temp_dir().join(format!("trs_pipe_{}.tmp", std::process::id()));
        std::fs::write(&tmpfile, input.as_bytes()).ok()?;
        let parse_cmd = Commands::Parse {
            parser: parser.with_file(tmpfile.clone()),
        };
        let mut ok = false;
        let parsed = crate::parse_out::capture(|| {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                router.route(&parse_cmd, self.ctx)
            }));
            ok = matches!(result, Ok(Ok(())));
        });
        let _ = std::fs::remove_file(&tmpfile);
        ok.then_some(parsed)
    }

    fn pick(&self, input: &str, parsed: &str, json: Option<&JsonRun>) -> usize {
        // A summary that dropped most of a large output must say where the
        // rest is, or the only way back is re-running the command.
        let dropped = crate::parse_out::take_dropped();
        let mostly_cut = input.len() >= RECOVERABLE_MIN_BYTES && parsed.len() * 10 <= input.len();
        let cut = dropped || mostly_cut || crate::anchor_guard::anchors_lost(input, parsed);
        // Nothing is never a summary of something: a parser that misread
        // its input and printed nothing would otherwise "win" on size.
        let parsed_nothing = parsed.trim().is_empty() && !input.trim().is_empty();
        if let Some(run) = json {
            run.finish(if parsed_nothing { input } else { parsed }, cut);
        }
        // Truth guard: parsers infer success from text, so an unrecognized
        // error format can read clean for a non-zero exit. Then the raw is
        // printed so the real error survives. A table claims nothing.
        let summary_hides_failure =
            !self.ctx.format.is_table() && !self.status.success() && !failure_is_visible(parsed);
        // Never-worse guard: ties go to raw too, the parse saved nothing.
        let smaller = self.wants_format || parsed.len() < input.len();
        if !smaller || summary_hides_failure || parsed_nothing {
            return self.print_as_is(input);
        }
        print!("{}", parsed);
        // Failures already get this from the footer.
        let pointer = if self.status.success() && cut {
            self.print_raw_path()
        } else {
            0
        };
        parsed.len() + pointer
    }

    fn passthrough(&self, input: &str, json: Option<&JsonRun>) -> usize {
        let max = crate::config::config().limits.passthrough_max_chars;
        let cut = crate::passthrough_cut::cut(input, max);
        if let Some(run) = json {
            match &cut {
                Some(c) => run.finish(c, true),
                None => run.finish(input, false),
            }
        }
        let text = match cut {
            Some(mut c) => {
                let saved =
                    save_tee_output(&full_cmd(self.cmd, self.args), self.stdout, self.stderr)
                        .map(|path| format!(", full output: {path}"))
                        .unwrap_or_default();
                c.push_str(&format!(
                    "\n[trs:passthrough cut to {} of {} chars{}]",
                    max,
                    input.len(),
                    saved
                ));
                c
            }
            None => input.to_string(),
        };
        print!("{}", text);
        text.len()
    }

    /// Save the raw output and print where. Returns bytes added.
    fn print_raw_path(&self) -> usize {
        match save_tee_output(&full_cmd(self.cmd, self.args), self.stdout, self.stderr) {
            Some(path) => {
                let line = format!("[trs] full output: {}\n", path);
                notice(self.ctx.format, &line);
                line.len()
            }
            None => 0,
        }
    }
}
