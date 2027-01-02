use super::*;
use std::fs;

const DIR: &str = "/home/me/.trs";

fn cfg(h: &tempfile::TempDir, text: Option<&str>) -> PathBuf {
    let p = h.path().join("config.toml");
    if let Some(t) = text {
        fs::write(&p, t).unwrap();
    }
    p
}

#[test]
fn creates_the_file_and_is_idempotent() {
    let h = tempfile::tempdir().unwrap();
    let p = cfg(&h, None);
    assert!(allow_trs_dir(&p, DIR, false).unwrap().is_some());
    assert!(grants(&read_doc(&p).unwrap(), DIR));
    assert!(allow_trs_dir(&p, DIR, false).unwrap().is_none());
    assert_eq!(roots(&read_doc(&p).unwrap()).unwrap().len(), 1);
}

#[test]
fn keeps_comments_and_other_settings_and_removes_cleanly() {
    let h = tempfile::tempdir().unwrap();
    let before = "# mine\nmodel = \"gpt-5\"\n\n[sandbox_workspace_write]\nnetwork_access = true\nwritable_roots = [\"/home/me/.docker\"]\n";
    let p = cfg(&h, Some(before));
    allow_trs_dir(&p, DIR, false).unwrap();
    let text = fs::read_to_string(&p).unwrap();
    assert!(text.starts_with("# mine\nmodel = \"gpt-5\""));
    assert!(text.contains("network_access = true"));
    assert!(text.contains(DIR));
    remove_trs_dir(&p, DIR, false).unwrap();
    assert_eq!(fs::read_to_string(&p).unwrap(), before);
}

#[test]
fn remove_drops_the_table_trs_created() {
    let h = tempfile::tempdir().unwrap();
    let p = cfg(&h, Some("model = \"gpt-5\"\n"));
    allow_trs_dir(&p, DIR, false).unwrap();
    assert!(remove_trs_dir(&p, DIR, false).unwrap().is_some());
    assert_eq!(fs::read_to_string(&p).unwrap().trim(), "model = \"gpt-5\"");
    assert!(remove_trs_dir(&p, DIR, false).unwrap().is_none());
}

#[test]
fn a_permission_profile_is_never_edited() {
    let h = tempfile::tempdir().unwrap();
    let before = "default_permissions = \":workspace\"\n";
    let p = cfg(&h, Some(before));
    let msg = allow_trs_dir(&p, DIR, false).unwrap().unwrap();
    assert!(msg.starts_with("note:"), "{msg}");
    assert_eq!(fs::read_to_string(&p).unwrap(), before);
}

#[test]
fn invalid_toml_is_left_untouched() {
    let h = tempfile::tempdir().unwrap();
    let p = cfg(&h, Some("[broken"));
    assert!(allow_trs_dir(&p, DIR, false).is_err());
    assert_eq!(fs::read_to_string(&p).unwrap(), "[broken");
}

#[test]
fn dry_run_writes_nothing() {
    let h = tempfile::tempdir().unwrap();
    let p = cfg(&h, None);
    assert!(allow_trs_dir(&p, DIR, true)
        .unwrap()
        .unwrap()
        .starts_with("would"));
    assert!(!p.exists());
}

#[test]
fn a_trailing_slash_counts_as_the_same_dir() {
    let h = tempfile::tempdir().unwrap();
    let p = cfg(
        &h,
        Some("[sandbox_workspace_write]\nwritable_roots = [\"/home/me/.trs/\"]\n"),
    );
    assert!(allow_trs_dir(&p, DIR, false).unwrap().is_none());
    assert!(remove_trs_dir(&p, DIR, false).unwrap().is_some());
}
