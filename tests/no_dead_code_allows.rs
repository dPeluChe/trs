//! `allow(dead_code)` hid about 8,000 unused lines (whole modules) from the
//! compiler. In a binary crate the unused lints are the only unused-code
//! signal, so shipped code keeps them on: delete what is unused instead.

use crate::support;

#[test]
fn production_code_does_not_silence_unused_lints() {
    let attr = regex::Regex::new(r"#!?\[\s*(allow|expect)\s*\(([^\]]*)\)\s*\]").unwrap();
    let lint = regex::Regex::new(r"\b(dead_code|unused|unused_imports)\b").unwrap();
    let mut hits = Vec::new();
    for (rel, text) in support::production_src_files() {
        for m in attr.captures_iter(&text) {
            if lint.is_match(&m[2]) {
                let line = text[..m.get(0).unwrap().start()].lines().count() + 1;
                hits.push(format!("{rel}:{line}: {}", &m[0]));
            }
        }
    }
    assert!(hits.is_empty(), "unused lints silenced in: {hits:#?}");
}

/// docs/CONVENTIONS.md: `?`, a handled case, or an `expect` that says why it
/// cannot fail.
#[test]
fn production_code_does_not_unwrap() {
    let mut hits = Vec::new();
    for (rel, text) in support::production_src_files() {
        let shipped = text.split("#[cfg(test)]\nmod ").next().unwrap();
        let lines = shipped.lines().enumerate();
        for (n, _) in lines.filter(|(_, line)| line.contains(".unwrap()")) {
            hits.push(format!("{rel}:{}", n + 1));
        }
    }
    assert!(hits.is_empty(), "unwrap() in production code: {hits:#?}");
}

/// Windows has no HOME: whoever reads it alone finds no home folder there.
#[test]
fn only_home_dir_reads_the_home_variable() {
    let mut hits = Vec::new();
    for (rel, text) in support::production_src_files() {
        if text.contains("var(\"HOME\")") || text.contains("var_os(\"HOME\")") {
            hits.push(rel);
        }
    }
    assert!(hits.is_empty(), "use tracker::home_dir() in: {hits:#?}");
}

/// A lint is silenced where it happens, with its reason, never for the crate.
#[test]
fn no_lint_is_silenced_for_the_whole_crate() {
    let main = std::fs::read_to_string("src/main.rs").unwrap();
    assert!(!main.contains("#![allow") && !main.contains("#![expect"));
}
