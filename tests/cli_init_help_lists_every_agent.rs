//! What the help and the pages say about agents, against the list in the binary.
//! The help is text in a clap comment and went stale twice: `trs init` hid ten
//! agents, and `trs output-saver` named five of fourteen.

use assert_cmd::Command;
use std::process::Output;

fn trs(args: &[&str]) -> Output {
    let mut trs = Command::cargo_bin("trs").unwrap();
    trs.args(args).output().unwrap()
}

/// The agents a command takes, from how it refuses `bogus`.
fn agents_of(args: &[&str]) -> Vec<String> {
    let out = trs(args);
    assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
    let said = String::from_utf8(out.stderr).unwrap();
    let (refusal, list) = said.split_once("Supported: ").unwrap();
    assert!(refusal.contains("'bogus'"), "{said}");
    list.trim().split(", ").map(String::from).collect()
}

/// How many of `agents` are words of `text` (`pi` is not in `pipe`).
fn named(agents: &[String], text: &str) -> usize {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .collect();
    agents
        .iter()
        .filter(|a| words.contains(&a.as_str()))
        .count()
}

fn help_of(command: &str) -> String {
    String::from_utf8(trs(&[command, "--help"]).stdout).unwrap()
}

#[test]
fn init_help_names_every_agent() {
    let agents = agents_of(&["init", "bogus"]);
    let help = help_of("init");
    assert_eq!(named(&agents, &help), agents.len(), "{agents:?}\n{help}");
    assert_eq!(agents, agents_of(&["uninstall", "bogus"]));
}

#[test]
fn output_saver_help_names_every_agent_or_none() {
    let agents = agents_of(&["output-saver", "bogus", "--install"]);
    let help = help_of("output-saver");
    let about = help.split("Usage:").next().unwrap();
    let named = named(&agents, about);
    assert!(named == 0 || named == agents.len(), "{about}");
}

#[test]
fn the_pages_count_the_agents_trs_supports() {
    for (args, count, pages) in [
        (
            ["init", "bogus"],
            18,
            &[
                ("AGENTS.md", "18 agents supported"),
                ("README.es.md", "Dieciocho agentes"),
                ("README.md", "Eighteen agents supported"),
                ("docs/index.html", "wires 18 agents"),
                ("docs/index.html", "eighteen agents"),
                ("docs/support/agents.md", "Eighteen AI coding agents"),
            ][..],
        ),
        (
            ["output-saver", "bogus"],
            14,
            &[
                ("README.es.md", "Catorce agentes"),
                ("README.md", "Fourteen agents supported"),
                ("docs/index.html", "<dt>14 agents</dt>"),
            ],
        ),
    ] {
        let agents = agents_of(&args);
        assert_eq!(agents.len(), count, "change it here and in {pages:?}");
        for (page, text) in pages {
            let page_text = std::fs::read_to_string(page).unwrap();
            assert!(page_text.contains(text), "{page} does not say `{text}`");
        }
    }
}
