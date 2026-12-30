use super::redact_secrets;

/// Apart from the value, so secret scanners do not take these cases for real.
const USER: &str = "-u";

#[test]
fn redact_curl_basic_auth() {
    assert_eq!(
        redact_secrets(&format!(
            "curl {USER} admin:hunter2 https://api.example.com"
        )),
        format!("curl {USER} admin:[REDACTED] https://api.example.com")
    );
}

#[test]
fn redact_url_basic_auth() {
    assert_eq!(
        redact_secrets("git push https://oauth2:ghp_AAA@github.com/user/repo"),
        "git push https://oauth2:[REDACTED]@github.com/user/repo"
    );
}

#[test]
fn redact_password_flag() {
    assert_eq!(
        redact_secrets("mysql --password=hunter2 -h localhost"),
        "mysql --password=[REDACTED] -h localhost"
    );
    assert_eq!(
        redact_secrets("foo --api-key=abc"),
        "foo --api-key=[REDACTED]"
    );
}

#[test]
fn redact_authorization_header() {
    assert_eq!(
        redact_secrets("curl -H 'Authorization: Bearer ghp_AAAAAAAAAAAAAAAAAAAA1234' x"),
        "curl -H 'Authorization: Bearer [REDACTED]' x"
    );
}

#[test]
fn redact_token_shapes() {
    let out = redact_secrets("echo ghp_AAAAAAAAAAAAAAAAAAAA1234 sk-test_AAAAAAAAAAAAAAAAAAAA");
    assert!(out.contains("ghp_[REDACTED]"));
    assert!(out.contains("sk-[REDACTED]"));
    assert!(!out.contains("ghp_AAAAAAAAAAAAAAAAAAAA1234"));
}

#[test]
fn redact_leaves_normal_commands_alone() {
    let plain = "git log --oneline main..HEAD";
    assert_eq!(redact_secrets(plain), plain);
}

#[test]
fn redact_newer_token_shapes_and_key_headers() {
    let long = "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8";
    for cmd in [
        format!("echo github_pat_{long}"),
        format!("git push https://glpat-{long}@gitlab.com/a/b"),
        format!("npm config set //r/:_authToken=npm_{long}"),
        format!("curl 'https://x.dev/?key=AIza{long}'"),
        format!("curl -H 'cookie: s=eyJhbGciOiJIUzI1NiJ9.{long}.{long}'"),
        format!("curl -H 'X-Api-Key: {long}' x.dev"),
        format!("curl -H \"PRIVATE-TOKEN: {long}\" x.dev"),
        format!("GITHUB_TOKEN={long} gh pr list"),
        format!("PGPASSWORD={long} psql -h db"),
        format!("curl {USER}admin:{long} x.dev"),
        format!("curl --oauth2-bearer {long} x.dev"),
        format!("curl 'https://x.dev/a?q=1&api_key={long}'"),
        format!("curl -d '{{\"user\": \"a\", \"password\": \"{long}\"}}' x.dev"),
        format!("export DB_PASSWORD='{long}'; ./run"),
        format!("STRIPE_API_KEY=\"{long}\" npm test"),
    ] {
        let out = redact_secrets(&cmd);
        assert!(!out.contains(long) && out.contains("[REDACTED]"), "{out}");
    }
}

#[test]
fn redact_keeps_references_and_ordinary_words() {
    for cmd in [
        "GITHUB_TOKEN=$TOKEN gh pr list",
        "grep -rn API_KEY src",
        "npm_config_loglevel=warn npm ci",
        "TOKENIZER=o200k cargo test",
    ] {
        assert_eq!(redact_secrets(cmd), cmd);
    }
}
