use super::*;
use crate::context_load::Server;
use std::collections::HashMap;

fn report() -> Report {
    let server = |name: &str, tools, tokens| Server {
        name: name.into(),
        tools,
        tokens,
    };
    Report {
        days: 14,
        load: SessionLoad {
            servers: vec![server("claude.ai Docs", 8, 1500), server("db", 2, 90)],
            skills: vec![
                ("small".into(), 10),
                ("big".into(), 300),
                ("plug:used".into(), 50),
            ],
        },
        usage: Usage {
            sessions: 3,
            mcp_calls: HashMap::from([("claude_ai_Docs".to_string(), 7)]),
            skills: HashSet::from(["used".to_string()]),
            resumes: 2,
            resume_share: 0.0512,
        },
    }
}

#[test]
fn the_text_says_what_was_never_used() {
    let text = report().text();
    let row = |name: &str| text.lines().find(|l| l.contains(name)).unwrap().to_string();
    assert!(row("claude.ai Docs").ends_with(" 7"), "{text}");
    assert!(row("db ").ends_with(" none"), "{text}");
    assert!(text.contains("Skills: 3 listed, ~360 tokens"), "{text}");
    assert!(
        text.contains("Not used in 14 days: 2, ~310 tokens"),
        "{text}"
    );
    assert!(text.contains("    big, small\n"), "{text}");
    assert!(text.contains("2 times") && text.contains("~5.1%"), "{text}");
}

#[test]
fn nothing_unused_gives_no_advice() {
    let mut r = report();
    r.usage.mcp_calls.insert("db".into(), 1);
    r.usage.skills.extend(["big".into(), "small".into()]);
    r.usage.resumes = 0;
    let text = r.text();
    assert!(
        !text.contains('\u{2192}') && !text.contains("Not used"),
        "{text}"
    );
}

#[test]
fn the_json_lists_every_unused_skill() {
    let j = report().json();
    assert_eq!(j["mcp_servers"][0]["calls"], 7);
    assert_eq!(j["mcp_servers"][1]["calls"], 0);
    assert_eq!(j["skills"]["unused"].as_array().unwrap().len(), 2);
    assert_eq!(j["long_pauses"]["cost_share_est"], 0.051);
}

#[test]
fn a_typed_skill_counts_only_inside_the_window() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let state = r#"{"skillUsage":{"old":{"lastUsedAt":1000},"new":{"lastUsedAt":9000}}}"#;
    std::fs::write(file.path(), state).unwrap();
    let since = UNIX_EPOCH + Duration::from_secs(5);
    let used = skills_typed(file.path(), since);
    assert_eq!(used, HashSet::from(["new".to_string()]));
    assert!(skills_typed(Path::new("/nonexistent"), since).is_empty());
}
