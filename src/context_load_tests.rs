use super::*;
use serde_json::json;

fn session(entries: &[Value]) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    let text: String = entries.iter().map(|e| format!("{e}\n")).collect();
    std::fs::write(file.path(), text).unwrap();
    file
}

fn load(entries: &[Value]) -> SessionLoad {
    read(session(entries).path()).expect("lists found")
}

fn list(attachment: Value) -> Value {
    json!({"type": "attachment", "attachment": attachment})
}

fn tools(added: &[&str], removed: &[&str]) -> Value {
    list(
        json!({"type": "deferred_tools_delta", "addedNames": added, "addedLines": added,
                "removedNames": removed}),
    )
}

fn compaction() -> Value {
    json!({"type": "system", "subtype": "compact_boundary"})
}

fn names(load: &SessionLoad) -> Vec<&str> {
    let mut n: Vec<&str> = load.servers.iter().map(|s| s.name.as_str()).collect();
    n.sort();
    n
}

#[test]
fn a_server_is_one_row_whatever_name_each_list_uses() {
    let l = load(&[
        list(
            json!({"type": "mcp_instructions_delta", "addedNames": ["claude.ai Docs"],
                    "addedBlocks": ["Read the guide before you write a doc."]}),
        ),
        tools(
            &["mcp__claude_ai_Docs__read", "mcp__claude_ai_Docs__write"],
            &[],
        ),
    ]);
    assert_eq!(names(&l), ["claude.ai Docs"]);
    assert_eq!(l.servers[0].tools, 2);
    assert!(l.servers[0].tokens > estimate_text_tokens("Read the guide before you write a doc."));
}

#[test]
fn a_compaction_starts_the_lists_again() {
    let l = load(&[
        tools(&["mcp__old__a"], &[]),
        compaction(),
        tools(&["mcp__new__a", "Cron"], &[]),
    ]);
    assert_eq!(names(&l), ["new"]);
}

#[test]
fn a_session_that_ends_at_a_compaction_keeps_its_last_lists() {
    let l = load(&[tools(&["mcp__a__x"], &[]), compaction(), compaction()]);
    assert_eq!(names(&l), ["a"]);
}

#[test]
fn removed_names_leave_and_repeated_ones_count_once() {
    let l = load(&[
        tools(&["mcp__a__x", "mcp__a__y", "mcp__b__x"], &[]),
        tools(&["mcp__a__x"], &["mcp__b__x"]),
    ]);
    assert_eq!(names(&l), ["a"]);
    assert_eq!(l.servers[0].tools, 2);
}

#[test]
fn full_schemas_count_when_tools_are_not_on_demand() {
    let l = load(&[list(json!({"type": "prompt_snapshot", "tools": [
        {"name": "Bash", "description": "x"},
        {"name": "mcp__db__query", "description": "Run a query. ".repeat(50)},
    ]}))]);
    assert_eq!(names(&l), ["db"]);
    assert!(l.servers[0].tokens > 100, "{:?}", l.servers);
}

#[test]
fn a_skill_keeps_every_line_of_its_description() {
    let content = "- one: first\n  - one is good for x\n- two: second\n- plug:three";
    let l = load(&[list(json!({"type": "skill_listing", "content": content,
                              "names": ["one", "two", "plug:three"]}))]);
    let found: Vec<&str> = l.skills.iter().map(|s| s.0.as_str()).collect();
    assert_eq!(found, ["one", "two", "plug:three"]);
    assert!(l.skills[0].1 > l.skills[1].1);
}

#[test]
fn text_that_quotes_a_list_is_not_a_list() {
    let quoted = tools(&["mcp__fake__x"], &[]).to_string();
    let file = session(&[json!({"message": {"role": "user", "content": quoted}})]);
    assert!(read(file.path()).is_none());
}

#[test]
fn the_folder_name_replaces_every_symbol() {
    let folder = project_folder(Path::new("/Users/me/_code_/my.app"));
    assert_eq!(folder, "-Users-me--code--my-app");
}
