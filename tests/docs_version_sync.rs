//! The site and install docs show the current release in a few fixed spots.
//! They went stale (v0.5.12 on usetrs.dev while npm served 0.8.9), so the
//! release PR now fails until they follow Cargo.toml.

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn pinned_versions_in_the_docs_are_the_current_release() {
    let tag = format!("v{VERSION}");
    for (file, needle) in [
        ("docs/index.html", format!("<span>{tag}</span>")),
        ("docs/index.html", format!("TRS_VERSION={tag}")),
        ("docs/support/install.md", format!("TRS_VERSION={tag}")),
        (
            "docs/support/install.md",
            format!("$env:TRS_VERSION = '{tag}'"),
        ),
        (
            "docs/support/install.md",
            format!("@dpeluche/trs@{VERSION}"),
        ),
        ("docs/features/doctor.md", format!("version: {VERSION}\n")),
        ("docs/install.sh", format!("TRS_VERSION={tag} ")),
    ] {
        assert!(
            read(file).contains(&needle),
            "{file} should contain `{needle}`: update the docs with the version bump"
        );
    }
}

/// The figure is public and also goes into the rules trs writes on the user's
/// machine, where it said 70% while the site said 60%.
#[test]
fn every_page_claims_the_same_savings() {
    for file in [
        "AGENTS.md",
        "Cargo.toml",
        "README.es.md",
        "README.md",
        "docs/index.html",
        "docs/llms.txt",
        "npm/README.md",
        "npm/package.json",
        "src/help.rs",
        "src/init_templates.rs",
    ] {
        let text = read(file).split_whitespace().collect::<Vec<_>>().join(" ");
        let claims: Vec<&str> = ["% of the tokens", "% fewer tokens"]
            .iter()
            .flat_map(|claim| text.match_indices(claim))
            .map(|(at, _)| text[..at].rsplit(' ').next().unwrap())
            .collect();
        // The READMEs show examples instead, and may add the figure later.
        let required = !file.starts_with("README");
        assert!(!(required && claims.is_empty()), "{file} makes no claim");
        assert!(claims.iter().all(|c| *c == "60"), "{file}: {claims:?}");
    }
}
