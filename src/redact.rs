//! Masks credentials in command text before it is logged or shared.
//!
//! By shape only, so it is not a vault: an internal hostname or a password on
//! its own has nothing to go by. What a rule takes for a secret and is not one
//! only makes the line less readable.

use std::sync::OnceLock;

use regex::Regex;

/// One shape. `$1` is what stays before the secret, and `$2` after it.
struct Rule {
    /// The rule is compiled only for a text with one of `hints` and one of `also`,
    /// in lower case, and each match holds both. All the rules take 1.7 ms, and
    /// this runs on every command.
    hints: &'static [&'static str],
    also: &'static [&'static str],
    /// Written with the names in `PARTS`.
    pattern: &'static str,
    regex: OnceLock<Regex>,
}

const fn rule(
    hints: &'static [&'static str],
    also: &'static [&'static str],
    pattern: &'static str,
) -> Rule {
    Rule {
        hints,
        also,
        pattern,
        regex: OnceLock::new(),
    }
}

impl Rule {
    fn may_match(&self, lower: &str) -> bool {
        let has = |any: &[&str]| any.iter().any(|hint| lower.contains(hint));
        has(self.hints) && has(self.also)
    }

    fn regex(&self) -> &Regex {
        self.regex.get_or_init(|| {
            let pattern = PARTS
                .iter()
                .fold(self.pattern.to_string(), |p, (name, part)| {
                    p.replace(name, part)
                });
            Regex::new(&pattern).expect("valid pattern")
        })
    }
}

const MASK: &str = "$1[REDACTED]$2";

const PARTS: [(&str, &str); 5] = [
    // A shell word. One that starts with `$` is a reference, not a secret.
    ("WORD", r#"(?:"[^"$][^"]*"|'[^']+'|[^\s'"$][^\s'"]*)"#),
    // The same, and it also ends at `;`, `&` or `|`.
    (
        "FIELD",
        r#"(?:"[^"$][^"]*"|'[^']+'|[^\s'"$;&|][^\s'";&|]*)"#,
    ),
    // The other arguments of the same command.
    ("ARGS", r"(?:[^;&|\n]*?\s)??"),
    (
        "NAME",
        "(?:token|secret|password|passwd|passphrase|_pass|(?:api|access|private)[-_]?key)",
    ),
    // `a=b; c=d`.
    (
        "COOKIES",
        r#"[^\s'"=;$]+=[^\s'";]*(?:;\s*[^\s'"=;]+=[^\s'";]*)*"#,
    ),
];

/// The hint is enough.
const ANY: &[&str] = &[""];

/// One of these is in each `NAME`.
const NAME_HINTS: &[&str] = &["token", "secret", "pass", "key"];

static RULES: [Rule; 25] = [
    // curl basic auth: the user stays.
    rule(
        &["-u"],
        &[":"],
        r#"((?:(?:^|\s)-u\s*|--user[= ])[^\s:]+:)[^\s'"]+"#,
    ),
    rule(
        &[
            "--pass", "--token", "--_token", "--auth", "--access", "--api", "--secret", "--client",
            "--oauth2",
        ],
        ANY,
        r"(?i)(--(?:password|passwd|passphrase|(?:auth|access)?[-_]?token|api[-_]?key|secret[-_]?access[-_]?key|client[-_]?secret|oauth2-bearer)[= ])WORD",
    ),
    // `-p` is the password only for some programs. mysql wants it attached: after
    // `-p ` comes the database.
    rule(
        &["mysql", "mariadb"],
        &["-p"],
        r#"((?:^|[\s;&|/('"])(?:mysql|mariadb)[a-z-]*(?:\s[^;&|\n]*?)?\s-p)WORD"#,
    ),
    rule(
        &["login"],
        &["-p"],
        r"(\b(?:docker|podman|nerdctl|buildah|skopeo|helm|oras|crane|oc|az)\sARGSlogin\sARGS-p[ =]?)WORD",
    ),
    // Without a user it is the port of `docker run --name mongo -p 27017:27017`.
    rule(
        &["mongo"],
        &["-p"],
        r"(\bmongo[a-z]*\sARGS(?:-u|--username)[ =][^;&|\n]*?\s-p[ =]?)WORD",
    ),
    // openssl: `-passin pass:x`.
    rule(&["-pass"], &["pass:"], r"(\s-pass(?:in|out)?\s+pass:)WORD"),
    // `npm config set <key> <value>`; with `=` the rule of the names has it.
    rule(
        &["_auth", "_password"],
        &["set"],
        r"(?i)(\b(?:npm|pnpm|yarn)\sARGSset\s+\S*_(?:authToken|auth|password)\s+)WORD",
    ),
    rule(&["sshpass"], ANY, r"(\bsshpass\sARGS-p[ =]?)WORD"),
    rule(&["redis-cli"], &["-a"], r"(\bredis-cli\sARGS-a[ =]?)WORD"),
    // `Authorization: <scheme> <value>`, and then a key with no scheme: one long
    // word or one with something other than letters.
    rule(
        &["authorization"],
        ANY,
        r#"(?i)(authorization:[ \t]*[a-z]{1,12}[ \t]+)[^\s'"$][^\s'"]*"#,
    ),
    rule(
        &["authorization"],
        ANY,
        r#"(?i)(authorization:[ \t]*)(?:[a-z]{13,}|[a-z]*[^a-z\s'"$\[])[^\s'"]*"#,
    ),
    rule(
        &["key:", "token:"],
        ANY,
        r#"(?i)((?:api-key|private-token|auth-token|x-[a-z-]*-(?:token|key)):\s*)[^\s'"$][^\s'"]*"#,
    ),
    // The values can have lost their quotes: history joins the arguments.
    rule(&["cookie:"], ANY, r#"(?i)(cookie:\s*['"]?)COOKIES"#),
    rule(
        &["--cookie"],
        &["curl"],
        r#"(?i)(\bcurl\sARGS--cookie[= ]\s*['"]?)COOKIES"#,
    ),
    rule(&["-b"], &["curl"], r#"(\bcurl\sARGS-b\s*['"]?)COOKIES"#),
    // `{"password": "x"}`, also with its quotes escaped inside another JSON.
    rule(
        NAME_HINTS,
        &["\""],
        r#"(?i)("[a-z0-9_-]*NAME\\?"\s*:\s*\\?")[^"$\\]+"#,
    ),
    rule(&["key="], ANY, r#"(?i)([?&]key=)[^\s'"&$]+"#),
    // A line of a YAML or INI file, which a command can write: `db_password: x`.
    rule(
        NAME_HINTS,
        &[": ", ":\t", "= ", "=\t"],
        r#"(?im)^([ \t>+-]*["']?[a-z0-9_.-]*NAME["']?(?:[ \t]*:[ \t]+|[ \t]+=[ \t]+))[^\s$].*$"#,
    ),
    // `NAME_TOKEN=x`, and `password=x` in a query, a body or an .env file.
    rule(
        &[
            "token=",
            "secret=",
            "password=",
            "passwd=",
            "passphrase=",
            "_pass=",
            "key=",
        ],
        ANY,
        r"(?i)(?-u:\b)([a-z0-9_.-]*NAME=)FIELD",
    ),
    // Basic auth in a URL: scheme://user:pass@host.
    rule(&["://"], &["@"], r"(://[^/\s:]*:)[^@\s]+(@)"),
    // Known tokens by their prefix.
    rule(
        &[
            "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "npm_", "hf_", "k_live_", "sk_test_",
        ],
        ANY,
        r"\b(gh[opusr]_|npm_|hf_|[sr]k_live_|sk_test_)[A-Za-z0-9]{20,}",
    ),
    rule(
        &["github_pat_", "aiza", "sk-", "glpat-", "xox"],
        ANY,
        r"\b(github_pat_|AIza|sk-|glpat-|xox[baprs]-)[A-Za-z0-9_-]{20,}",
    ),
    rule(&["akia", "asia"], ANY, r"\b(AKIA|ASIA)[0-9A-Z]{16}\b"),
    rule(
        &["eyj"],
        ANY,
        r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+",
    ),
    // To the end of the text when the output was cut before the last line.
    rule(
        &["private key"],
        ANY,
        r"(?s)(-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----).*?(-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)",
    ),
];

/// A line `NAME=x y` of an .env file. Only for the output of commands: in
/// `NAME=x cmd` it would take the command too.
static OUTPUT_RULES: [Rule; 1] = [rule(
    NAME_HINTS,
    &[":", "="],
    r#"(?im)^([ \t>+-]*["']?[a-z0-9_.-]*NAME["']?[ \t]*[:=][ \t]*)[^\s$].*$"#,
)];

/// The command line that trs saves, joined with spaces. In `--passphrase 'two words'`
/// only the arguments say where the secret ends, so it is masked before they are joined.
pub(crate) fn masked_cmd(cmd: &str, args: &[String]) -> String {
    // Not a space for the rules, and not something people type.
    const INSIDE: &str = "\u{1f}";
    // The flags of the rules. Not every argument: in `sh -c 'TOKEN=x npm test'` the
    // secret is one word.
    const FLAGS: [&str; 4] = ["--", "-p", "-u", "-a"];
    let mut line = cmd.to_string();
    let mut after_flag = false;
    for arg in args {
        let is_flag = FLAGS.iter().any(|flag| arg.starts_with(flag));
        line.push(' ');
        if after_flag || is_flag {
            line.push_str(&arg.replace(' ', INSIDE));
        } else {
            line.push_str(arg);
        }
        after_flag = arg.starts_with("--") || FLAGS.contains(&arg.as_str());
    }
    redact_secrets(&redact_secrets(&line).replace(INSIDE, " "))
}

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
        if rule.may_match(&lower) {
            out = rule.regex().replace_all(&out, MASK).into_owned();
        }
    }
    out
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
