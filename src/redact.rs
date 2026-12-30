//! Masks credentials in command text before it is logged or shared.

/// Replace common credential patterns in a command string with `[REDACTED]`
/// so they don't land in history.jsonl. Patterns covered:
///
/// - `-u user:pass` / `--user user:pass` (curl basic auth) — replace pass.
/// - `--password=...` / `-p ...` (only when followed by non-flag value).
/// - `--token=...`, `--api-key=...`, `--secret-access-key=...`.
/// - Bearer / Basic in inline `Authorization:` headers.
/// - Basic-auth in URLs: `https://user:pass@host`.
/// - Key headers (`X-Api-Key:`, `PRIVATE-TOKEN:`) and `NAME_TOKEN=value` words.
/// - Common token prefixes inline: `ghp_` and siblings, `github_pat_`,
///   `glpat-`, `npm_`, `AIza`, `xoxb-`, `sk-`, `AKIA`, and JWTs.
///
/// Deliberately conservative — false positives mangle the cmd but never
/// drop signal. False negatives are acceptable (heuristic; not a vault).
pub(crate) fn redact_secrets(cmd: &str) -> String {
    use std::sync::OnceLock;
    static RULES: OnceLock<Vec<(regex::Regex, &'static str)>> = OnceLock::new();
    let rules = RULES.get_or_init(|| {
        let raw: &[(&str, &str)] = &[
            // -u user:pass (curl basic auth) — preserve user, redact pass.
            // Stops at whitespace OR quote chars so trailing `'` / `"`
            // from shell-quoted args isn't swallowed.
            (r#"((?:^|\s)-u\s*[^\s:]+:)[^\s'"]+"#, "$1[REDACTED]"),
            (r#"(--user[= ][^\s:]+:)[^\s'"]+"#, "$1[REDACTED]"),
            (
                r#"(--(?:password|token|api[-_]?key|secret[-_]?access[-_]?key|access[-_]?token|client[-_]?secret|oauth2-bearer)[= ])[^\s'"]+"#,
                "$1[REDACTED]",
            ),
            (r#"(?i)(authorization:\s*(?:bearer|basic)\s+)[^\s'"]+"#, "$1[REDACTED]"),
            (
                r#"(?i)((?:x-api-key|api-key|private-token|x-auth-token):\s*)[^\s'"]+"#,
                "$1[REDACTED]",
            ),
            // `?api_key=x`, `{"password": "x"}`.
            (
                r#"(?i)([?&](?:api[-_]?key|key|token|access_token|secret|password)=)[^\s'"&$]+"#,
                "$1[REDACTED]",
            ),
            (
                r#"(?i)("(?:password|passwd|secret|token|api[-_]?key|access_token|client_secret)"\s*:\s*")[^"$]+"#,
                "$1[REDACTED]",
            ),
            // `$VAR` is a reference, not a secret.
            (
                r#"\b([A-Z0-9_]*(?:TOKEN|SECRET|PASSWORD|PASSWD|API_KEY|ACCESS_KEY|PRIVATE_KEY)=)(?:"[^"$]+"|'[^']+'|[^\s'"$;&|]+)"#,
                "$1[REDACTED]",
            ),
            // Basic-auth embedded in URLs: scheme://user:pass@host.
            (r"(://[^/\s:]+:)[^@\s]+(@)", "$1[REDACTED]$2"),
            // Known token shapes by prefix — opaque secret part only.
            (r"\b(ghp_|gho_|ghu_|ghs_|ghr_)[A-Za-z0-9]{20,}\b", "${1}[REDACTED]"),
            (r"\b(github_pat_|npm_|AIza)[A-Za-z0-9_-]{20,}", "$1[REDACTED]"),
            (r"\bglpat-[A-Za-z0-9_-]{16,}", "glpat-[REDACTED]"),
            (r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+", "[REDACTED]"),
            (r"\bsk-[A-Za-z0-9_-]{20,}\b", "sk-[REDACTED]"),
            (r"\bAKIA[0-9A-Z]{16}\b", "AKIA[REDACTED]"),
            (r"\b(xox[baprs])-[A-Za-z0-9-]{10,}\b", "$1-[REDACTED]"),
        ];
        raw.iter()
            .filter_map(|(pat, repl)| regex::Regex::new(pat).ok().map(|r| (r, *repl)))
            .collect()
    });
    let mut out = cmd.to_string();
    for (re, repl) in rules.iter() {
        out = re.replace_all(&out, *repl).into_owned();
    }
    out
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
