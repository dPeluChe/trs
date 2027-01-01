//! Argument-shape helpers for `main.rs`: deciding whether an invocation
//! bypasses clap entirely, and reading a human token budget. Split out to
//! keep `main.rs` about dispatch.

/// Check if args[1] is an external command (not a trs subcommand or flag).
/// This allows bypassing the full clap parser for the hot path.
pub(crate) fn is_external_fast_path(args: &[String]) -> bool {
    if args.len() < 2 {
        return false;
    }
    let first = args[1].as_str();
    !first.starts_with('-') && !is_trs_subcommand(first)
}

pub(crate) fn is_trs_subcommand(first: &str) -> bool {
    // Known trs subcommands (and aliases) that must go through clap.
    // `every_clap_subcommand_takes_the_clap_path` pins this against the clap
    // definition: a name missing here does not error, it silently becomes an
    // external command lookup and the subcommand appears not to exist.
    matches!(
        first,
        "parse"
            | "search"
            | "replace"
            | "run"
            | "tail"
            | "clean"
            | "trim"
            | "report"
            | "html2md"
            | "txt2md"
            | "is-clean"
            | "clean?"
            | "repo-clean"
            | "read"
            | "json"
            | "err"
            | "rewrite"
            | "discover"
            | "init"
            | "uninstall"
            | "doctor"
            | "benchmark"
            | "diff"
            | "ingest"
            | "audit-docs"
            | "output-saver"
            | "upgrade"
            | "debug-info"
            | "history"
            | "stats"
            | "raw"
            | "help"
            | "--help"
            | "-h"
            | "--version"
            | "-V"
    )
}

/// Exit status of a tool whose reader went away (128 + SIGPIPE), the same a
/// shell reports for `git log | head`.
pub(crate) const CLOSED_PIPE_EXIT: i32 = 141;

/// Whether a panic message is `print!` failing because the other end of the
/// pipe closed: `trs git log | head` must end quietly, not with a backtrace
/// hint and status 101.
pub(crate) fn is_closed_pipe_panic(msg: &str) -> bool {
    msg.starts_with("failed printing to std")
        && (msg.contains("Broken pipe") || msg.contains("pipe is being closed"))
}

/// Parse token budget string: "128k" -> 128000, "1.5m" -> 1500000, "64000" -> 64000
pub(crate) fn parse_token_budget(s: &str) -> Result<usize, String> {
    let text = s.trim().to_lowercase();
    let (number, unit) = match (text.strip_suffix('k'), text.strip_suffix('m')) {
        (Some(n), _) => (n, 1e3),
        (_, Some(n)) => (n, 1e6),
        _ => (text.as_str(), 1.0),
    };
    let digits = number.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    match number.parse::<f64>() {
        Ok(n) if digits => Ok((n * unit) as usize),
        _ => Err("expected a number of tokens, such as 64000 or 128k".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_budget_is_a_number_or_an_error() {
        for (text, tokens) in [
            ("64000", 64_000),
            ("128k", 128_000),
            ("1.5K", 1_500),
            ("2m", 2_000_000),
            ("0", 0),
        ] {
            assert_eq!(parse_token_budget(text), Ok(tokens), "{text}");
        }
        for text in ["", "k", "xyz", "12q", "-5k", "inf", "nank", "1e3"] {
            assert!(parse_token_budget(text).is_err(), "{text}");
        }
    }

    #[test]
    fn only_a_closed_output_pipe_is_quiet() {
        assert!(is_closed_pipe_panic(
            "failed printing to stdout: Broken pipe (os error 32)"
        ));
        assert!(is_closed_pipe_panic(
            "failed printing to stderr: Broken pipe (os error 32)"
        ));
        assert!(is_closed_pipe_panic(
            "failed printing to stdout: The pipe is being closed. (os error 232)"
        ));
        assert!(!is_closed_pipe_panic(
            "failed printing to stdout: No space left on device"
        ));
        assert!(!is_closed_pipe_panic("index out of bounds: the len is 3"));
        assert!(!is_closed_pipe_panic(
            "called `Result::unwrap()` on an `Err` value: Broken pipe"
        ));
    }
}
