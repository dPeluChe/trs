use super::*;

const DIR: &str = "/home/me/.trs";

fn read(home: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(sandbox_file(home)).unwrap()).unwrap()
}

#[test]
fn creates_the_file_when_missing_and_is_idempotent() {
    let h = tempfile::tempdir().unwrap();
    assert!(allow_trs_dir(h.path(), DIR, false).unwrap().is_some());
    assert_eq!(read(h.path())[KEY], serde_json::json!([DIR]));
    assert!(allow_trs_dir(h.path(), DIR, false).unwrap().is_none());
    assert_eq!(read(h.path())[KEY], serde_json::json!([DIR]));
}

#[test]
fn keeps_the_users_paths_and_other_settings() {
    let h = tempfile::tempdir().unwrap();
    fs::create_dir_all(h.path().join(".cursor")).unwrap();
    fs::write(
        sandbox_file(h.path()),
        r#"{"additionalReadwritePaths":["/home/me/.docker"],"networkPolicy":{"default":"allow"}}"#,
    )
    .unwrap();
    allow_trs_dir(h.path(), DIR, false).unwrap();
    let v = read(h.path());
    assert_eq!(v[KEY], serde_json::json!(["/home/me/.docker", DIR]));
    assert_eq!(v["networkPolicy"]["default"], "allow");

    remove_trs_dir(h.path(), DIR, false).unwrap();
    let v = read(h.path());
    assert_eq!(v[KEY], serde_json::json!(["/home/me/.docker"]));
    assert_eq!(v["networkPolicy"]["default"], "allow");
}

#[test]
fn remove_deletes_a_file_left_empty() {
    let h = tempfile::tempdir().unwrap();
    allow_trs_dir(h.path(), DIR, false).unwrap();
    assert!(remove_trs_dir(h.path(), DIR, false).unwrap().is_some());
    assert!(!sandbox_file(h.path()).exists());
    assert!(remove_trs_dir(h.path(), DIR, false).unwrap().is_none());
}

#[test]
fn invalid_json_is_left_untouched() {
    let h = tempfile::tempdir().unwrap();
    fs::create_dir_all(h.path().join(".cursor")).unwrap();
    fs::write(sandbox_file(h.path()), "{ not json").unwrap();
    assert!(allow_trs_dir(h.path(), DIR, false).is_err());
    assert_eq!(
        fs::read_to_string(sandbox_file(h.path())).unwrap(),
        "{ not json"
    );
}

#[test]
fn dry_run_writes_nothing() {
    let h = tempfile::tempdir().unwrap();
    let msg = allow_trs_dir(h.path(), DIR, true).unwrap().unwrap();
    assert!(msg.starts_with("would"));
    assert!(!sandbox_file(h.path()).exists());
}

#[test]
fn a_trailing_slash_counts_as_the_same_dir() {
    let h = tempfile::tempdir().unwrap();
    fs::create_dir_all(h.path().join(".cursor")).unwrap();
    fs::write(
        sandbox_file(h.path()),
        r#"{"additionalReadwritePaths":["/home/me/.trs/"]}"#,
    )
    .unwrap();
    assert!(allow_trs_dir(h.path(), DIR, false).unwrap().is_none());
    assert!(remove_trs_dir(h.path(), DIR, false).unwrap().is_some());
    assert!(!sandbox_file(h.path()).exists());
}

#[test]
fn entries_that_are_not_strings_survive() {
    let h = tempfile::tempdir().unwrap();
    fs::create_dir_all(h.path().join(".cursor")).unwrap();
    fs::write(
        sandbox_file(h.path()),
        r#"{"additionalReadwritePaths":[42]}"#,
    )
    .unwrap();
    allow_trs_dir(h.path(), DIR, false).unwrap();
    assert_eq!(read(h.path())[KEY], serde_json::json!([42, DIR]));
    remove_trs_dir(h.path(), DIR, false).unwrap();
    assert_eq!(read(h.path())[KEY], serde_json::json!([42]));
}
