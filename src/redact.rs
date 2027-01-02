//! Masks credentials in command text before it is logged or shared.
//!
//! By shape only, so it is not a vault: an internal hostname or a password on
//! its own has nothing to go by. What a rule takes for a secret and is not one
//! only makes the line less readable.

use std::sync::OnceLock;

use regex::Regex;

/// One shape. `$1` is the part that stays, before the secret.
struct Rule {
    /// The rule is compiled only for a text with one of these, in lower case:
    /// all of them took 1.6 ms of every command.
    hints: &'static [&'static str],
    /// `WORD` is a shell word; `FIELD`, one that also ends at `;`, `&` or `|`.
    pattern: &'static str,
    replace: &'static str,
    regex: OnceLock<Option<Regex>>,
}

const fn rule(
    hints: &'static [&'static str],
    pattern: &'static str,
    replace: &'static str,
) -> Rule {
    Rule {
        hints,
        pattern,
        replace,
        regex: OnceLock::new(),
    }
}

const MASK: &str = "$1[REDACTED]";

/// A value that starts with `$` is a reference, not a secret.
const WORD: &str = r#"(?:"[^"$][^"]*"|'[^']+'|[^\s'"$][^\s'"]*)"#;
const FIELD: &str = r#"(?:"[^"$][^"]*"|'[^']+'|[^\s'"$;&|][^\s'";&|]*)"#;

static RULES: [Rule; 22] = [
    // curl basic auth: the user stays.
    rule(&["-u"], r#"((?:^|\s)-u\s*[^\s:]+:)[^\s'"]+"#, MASK),
    rule(&["--user"], r#"(--user[= ][^\s:]+:)[^\s'"]+"#, MASK),
    rule(
        &["--pass", "token", "key", "secret", "oauth2"],
        r"(?i)(--(?:password|passwd|passphrase|(?:auth|access)?[-_]?token|api[-_]?key|secret[-_]?access[-_]?key|client[-_]?secret|oauth2-bearer)[= ])WORD",
        MASK,
    ),
    // `-p` is the password only for some programs. mysql wants it attached: after
    // `-p ` comes the database.
    rule(
        &["mysql", "mariadb"],
        r"((?:^|[\s;&|/(])(?:mysql|mariadb)[a-z-]*(?:\s[^;&|\n]*?)?\s-p)WORD",
        MASK,
    ),
    rule(
        &["login"],
        r"(\b(?:docker|podman|nerdctl|buildah|skopeo|helm|oras|crane|oc|az)\s(?:[^;&|\n]*?\s)??login\s(?:[^;&|\n]*?\s)??-p[ =]?)WORD",
        MASK,
    ),
    // Without a user it is the port of `docker run --name mongo -p 27017:27017`.
    rule(
        &["mongo"],
        r"(\bmongo[a-z]*\s(?:[^;&|\n]*?\s)??(?:-u|--username)[ =][^;&|\n]*?\s-p[ =]?)WORD",
        MASK,
    ),
    rule(
        &["sshpass"],
        r"(\bsshpass\s(?:[^;&|\n]*?\s)??-p[ =]?)WORD",
        MASK,
    ),
    rule(
        &["redis-cli"],
        r"(\bredis-cli\s(?:[^;&|\n]*?\s)??-a[ =]?)WORD",
        MASK,
    ),
    // `Authorization: <scheme> <value>`, and then a key with no scheme: one long
    // word or one with something other than letters.
    rule(
        &["authorization"],
        r#"(?i)(authorization:[ \t]*[a-z]{1,12}[ \t]+)[^\s'"$][^\s'"]*"#,
        MASK,
    ),
    rule(
        &["authorization"],
        r#"(?i)(authorization:[ \t]*)(?:[a-z]{13,}|[a-z]*[^a-z\s'"$\[])[^\s'"]*"#,
        MASK,
    ),
    rule(
        &["key:", "token:"],
        r#"(?i)((?:api-key|private-token|auth-token|x-[a-z-]*-token):\s*)[^\s'"$][^\s'"]*"#,
        MASK,
    ),
    // The values can have lost their quotes: history joins the arguments.
    rule(
        &["cookie"],
        r#"(?i)((?:cookie:|\bcurl\s(?:[^;&|\n]*?\s)??--cookie[= ])\s*['"]?)[^\s'"=;$]+=[^\s'";]*(?:;\s*[^\s'"=;]+=[^\s'";]*)*"#,
        MASK,
    ),
    rule(
        &["-b"],
        r#"(\bcurl\s(?:[^;&|\n]*?\s)??-b\s*['"]?)[^\s'"=;$]+=[^\s'";]*(?:;\s*[^\s'"=;]+=[^\s'";]*)*"#,
        MASK,
    ),
    // `{"password": "x"}`, also with its quotes escaped inside another JSON.
    rule(
        &["\":", "\" :"],
        r#"(?i)("(?:password|passwd|secret|token|api[-_]?key|access_token|refresh_token|client_secret|private_key)\\?"\s*:\s*\\?")[^"$\\]+"#,
        MASK,
    ),
    rule(&["key="], r#"(?i)([?&]key=)[^\s'"&$]+"#, MASK),
    // `NAME_TOKEN=x`, and `password=x` in a query, a body or an .env file.
    rule(
        &["token=", "secret=", "passw", "phrase=", "key=", "_pass="],
        r"(?i)\b([a-z0-9_.-]*(?:token|secret|password|passwd|passphrase|api[-_]?key|access[-_]?key|private[-_]?key|_pass)=)FIELD",
        MASK,
    ),
    // Basic auth in a URL: scheme://user:pass@host.
    rule(&["://"], r"(://[^/\s:]*:)[^@\s]+@", "$1[REDACTED]@"),
    // Known tokens by their prefix.
    rule(
        &[
            "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "npm_", "hf_", "k_live_", "sk_test_",
        ],
        r"\b(gh[opusr]_|npm_|hf_|[sr]k_live_|sk_test_)[A-Za-z0-9]{20,}",
        MASK,
    ),
    rule(
        &["github_pat_", "aiza", "sk-", "glpat-", "xox"],
        r"\b(github_pat_|AIza|sk-|glpat-|xox[baprs]-)[A-Za-z0-9_-]{20,}",
        MASK,
    ),
    rule(&["akia", "asia"], r"\b(AKIA|ASIA)[0-9A-Z]{16}\b", MASK),
    rule(
        &["eyj"],
        r"\b()eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+",
        MASK,
    ),
    // To the end of the text when the output was cut before the last line.
    rule(
        &["private key"],
        r"(?s)(-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----).*?(-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)",
        "$1[REDACTED]$2",
    ),
];

/// A line of an .env, YAML or INI file: `db_password: x`. Only for the output of
/// commands: in a command it would take the rest of the line.
static OUTPUT_RULES: [Rule; 1] = [rule(
    &["token", "secret", "passw", "passphrase", "key"],
    r#"(?im)^([ \t>+-]*["']?[\w.-]*(?:token|secret|password|passwd|passphrase|api[-_]?key|access[-_]?key|private[-_]?key)["']?[ \t]*[:=][ \t]*)[^\s$].*$"#,
    MASK,
)];

/// `cmd` with `[REDACTED]` in place of what looks like a credential.
pub(crate) fn redact_secrets(cmd: &str) -> String {
    apply(&RULES, cmd)
}

/// The same for the output of a command, which can hold whole files.
pub(crate) fn redact_output(text: &str) -> String {
    apply(&OUTPUT_RULES, &apply(&RULES, text))
}

fn apply(rules: &[Rule], text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = text.to_string();
    for rule in rules {
        if !rule.hints.iter().any(|hint| lower.contains(hint)) {
            continue;
        }
        let regex = rule.regex.get_or_init(|| {
            Regex::new(&rule.pattern.replace("WORD", WORD).replace("FIELD", FIELD)).ok()
        });
        if let Some(regex) = regex {
            out = regex.replace_all(&out, rule.replace).into_owned();
        }
    }
    out
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
