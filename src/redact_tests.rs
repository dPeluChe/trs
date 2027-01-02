use super::{masked_cmd, redact_output, redact_secrets, MASK, OUTPUT_RULES, RULES};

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

/// `<s>` is the secret. In parts, because a secret scanner takes the whole lines
/// for real.
fn with_secrets(text: &str) -> String {
    text.replace("<s>", "SECRET")
        .replace("<k>", "PRIVATE KEY")
        .replace("<u>", "postgres://")
}

const COMMANDS: [&str; 48] = [
    "openssl pkcs12 -export -in a.pem -passout pass:<s>",
    "openssl enc -aes-256-cbc -pass pass:<s> -in a",
    "npm config set //r.dev/:_authToken <s>",
    "pnpm config set _password <s>",
    "curl -H 'X-Auth-Key: <s>' x.dev",
    "mysql -p<s>",
    "mysqldump -u root -p'<s>' shop",
    "sudo mariadb -h db -p<s> shop",
    "docker login -u me -p <s> ghcr.io",
    "docker login -u me -p<s>",
    "helm registry login -u me -p <s> ghcr.io",
    "mongosh -u admin -p <s> --host db",
    "sshpass -p <s> ssh -p 22 me@host",
    "redis-cli -h db -a <s> ping",
    "curl -H Authorization: token <s> https://x.dev",
    "curl -H 'Authorization: Token <s>' x.dev",
    "curl -H 'Authorization: lin_api_<s>' x.dev",
    "curl -H 'Authorization: <s><s><s>' x.dev",
    "curl -H 'Proxy-Authorization: Basic <s>' x.dev",
    "curl -H 'X-Vault-Token: <s>' x.dev",
    "curl -H Cookie: sid=<s> x.dev",
    "curl -H 'Cookie: a=<s>; b=<s>' x.dev",
    "curl -b 'sid=<s>' x.dev",
    "curl -s --cookie sid=<s> x.dev",
    "curl -d password=<s> x.dev",
    "curl -d 'user=a&Password=<s>&x=1' x.dev",
    "curl --data-urlencode 'client_secret=<s>' x.dev",
    "curl -F token=<s> x.dev",
    "http POST x.dev password=<s>",
    "db_password=<s> ./run",
    "DB_PASS=<s> ./run",
    "foo --db-password=<s>",
    "foo --password '<s> <s>'",
    "foo --password=<s>$<s>;<s>",
    "kubectl create secret generic x --from-literal=password=<s>",
    "psql <u>app:<s>@db/shop",
    "redis-cli -u redis://:<s>@db:6379",
    "foo {\\\"password\\\": \\\"<s>\\\"}",
    "curl -d '{\"passphrase\"  : \"<s>\", \"aws_access_key\":\"<s>\"}' x.dev",
    "curl -H 'Cookie: a=<s>' --cookie b=<s> x.dev",
    "curl -b a=<s> --cookie b=<s> x.dev",
    "curl --user me:<s> x.dev",
    "contraseña_password=<s> ./run",
    "sh -c 'mysql -p<s> shop'",
    "cat > c.yml <<EOF\n  db_password: <s> <s>\nEOF",
    "cat > c.ini <<EOF\nsmtp_pass = <s>\nEOF",
    "aws configure set aws_access_key_id AKIA<s>ABCDEFGHIJ --secret-access-key <s>",
    "echo '-----BEGIN RSA <k>-----\n<s>\n-----END RSA <k>-----' > k",
];

#[test]
fn a_secret_is_masked_and_the_rest_of_the_command_stays() {
    for cmd in COMMANDS.map(with_secrets) {
        let out = redact_secrets(&cmd);
        assert!(!out.contains("SECRET"), "{cmd}\n  gave {out}");
        assert!(out.contains("[REDACTED]"), "{cmd}\n  gave {out}");
        assert_eq!(redact_secrets(&out), out, "a second pass changed {cmd}");
        let first = cmd.split([' ', '=']).next().unwrap();
        assert!(out.starts_with(first), "{cmd}\n  gave {out}");
    }
    assert_eq!(
        redact_secrets("curl -d 'user=a&password=x1&page=2' -H 'Cookie: a=b; c=d' x.dev/p"),
        "curl -d 'user=a&password=[REDACTED]&page=2' -H 'Cookie: [REDACTED]' x.dev/p"
    );
}

#[test]
fn a_flag_that_is_not_a_password_stays() {
    for cmd in [
        "mkdir -p src/login/deep",
        "cp -p a b",
        "mysql -u root -p shop",
        "mysql -h db -P3306 shop",
        "psql -h db -p 5433 shop",
        "gh auth login -p ssh",
        "docker run --name mongo -p 27017:27017 mongo:7",
        "docker login -u me --password-stdin ghcr.io",
        "docker login -u me -p $REGISTRY_TOKEN",
        "curl -H 'Authorization: Bearer $TOKEN' x.dev",
        "curl -b cookies.txt x.dev",
        "curl -H \"Cookie: $SESSION\" x.dev",
        "git checkout -b feature=x",
        "grep -rn 'password=' src",
        "git commit -m 'fix: the token: and key: fields of login'",
        "ssh-keygen -t ed25519 -f key",
        "npm_config_loglevel=warn npm ci",
        "cargo test redact -- --nocapture",
        "curl http://localhost:3000/a?page=2&sort=key",
    ] {
        assert_eq!(redact_secrets(cmd), cmd);
    }
}

#[test]
fn a_rule_never_matches_without_one_of_its_hints() {
    let text = COMMANDS.map(with_secrets).join("\n");
    for text in COMMANDS.map(with_secrets).iter().chain([&text]) {
        let lower = text.to_ascii_lowercase();
        for rule in RULES.iter().chain(&OUTPUT_RULES) {
            if !rule.may_match(&lower) {
                assert_eq!(rule.regex().replace_all(text, MASK), *text);
            }
        }
    }
}

#[test]
fn the_output_of_a_command_loses_its_keys_too() {
    let text = with_secrets(
        "\
DB_HOST=db.internal
API_KEY=<s>
db_password: <s> <s>
  \"client_secret\": \"<s>\",
+token = <s>
Set-Cookie: sid=<s>; Path=/; HttpOnly
-----BEGIN OPENSSH <k>-----
<s>
<s>
-----END OPENSSH <k>-----
error: unexpected token: found `}`
3 tokens saved, 12 keys: a, b",
    );
    let out = redact_output(&text);
    assert!(!out.contains("SECRET"), "{out}");
    for kept in [
        "DB_HOST=db.internal",
        "db_password: [REDACTED]\n",
        "PRIVATE KEY-----[REDACTED]-----END",
        "error: unexpected token: found `}`",
        "3 tokens saved, 12 keys: a, b",
    ] {
        assert!(out.contains(kept), "no {kept:?} in {out}");
    }
    assert_eq!(redact_output(&out), out);

    let cut = with_secrets("ok\n-----BEGIN <k>-----\n<s>\nSECR");
    assert_eq!(
        redact_output(&cut),
        with_secrets("ok\n-----BEGIN <k>-----[REDACTED]")
    );
}

#[test]
fn a_secret_of_several_words_is_masked_whole() {
    for (args, saved) in [
        (
            &["gpg", "--passphrase", "two words", "-d", "a"][..],
            "gpg --passphrase [REDACTED] -d a",
        ),
        (
            &["x", "--password=two words", "b c"],
            "x --password=[REDACTED] b c",
        ),
        (&["mysql", "-ptwo words", "shop"], "mysql -p[REDACTED] shop"),
        (
            &["docker", "login", "-p", "two words", "r.dev"],
            "docker login -p [REDACTED] r.dev",
        ),
        (
            &["curl", USER, "me:two words", "x.dev"],
            "curl -u me:[REDACTED] x.dev",
        ),
        (
            &["redis-cli", "-a", "two words", "ping"],
            "redis-cli -a [REDACTED] ping",
        ),
        (
            &["sudo", "-u", "me", "sh", "-c", "a b"],
            "sudo -u me sh -c a b",
        ),
        (
            &["curl", "-H", "Authorization: Bearer abc", "x.dev"],
            "curl -H Authorization: Bearer [REDACTED] x.dev",
        ),
        (
            &["sh", "-c", "API_KEY=abc npm test"],
            "sh -c API_KEY=[REDACTED] npm test",
        ),
        (&["git", "commit", "-m", "a b"], "git commit -m a b"),
    ] {
        let rest: Vec<String> = args[1..].iter().map(|a| a.to_string()).collect();
        assert_eq!(masked_cmd(args[0], &rest), saved);
    }
}
