use super::*;

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    for f in ["a.rs", "b.rs", "src/c.rs"] {
        std::fs::write(dir.path().join(f), "x\n").unwrap();
    }
    dir
}

/// The files of each reading command, relative to the project.
fn read(cmd: &str) -> Vec<Vec<String>> {
    let dir = project();
    let relative = |f: &String| {
        let rest = Path::new(f).strip_prefix(dir.path()).unwrap();
        rest.to_string_lossy().replace('\\', "/")
    };
    files_read(cmd, dir.path())
        .iter()
        .map(|(_, files)| files.iter().map(relative).collect())
        .collect()
}

#[test]
fn finds_the_files_a_command_opens() {
    for (cmd, files) in [
        ("cat a.rs", vec![vec!["a.rs"]]),
        ("cat a.rs b.rs", vec![vec!["a.rs", "b.rs"]]),
        ("sed -n '1,20p' a.rs", vec![vec!["a.rs"]]),
        ("awk 'NR<5' ./src/../a.rs", vec![vec!["a.rs"]]),
        ("head -n 5 a.rs | grep x", vec![vec!["a.rs"]]),
        (
            "cd src && sed -n 1p c.rs; cat ../b.rs",
            vec![vec!["src/c.rs"], vec!["b.rs"]],
        ),
        (
            "git status && LC_ALL=C nl -ba a.rs 2>/dev/null",
            vec![vec!["a.rs"]],
        ),
    ] {
        assert_eq!(read(cmd), files, "{cmd}");
    }
}

#[test]
fn a_write_or_an_unknown_name_is_not_a_read() {
    for cmd in [
        "cat > a.rs",
        "cat <<'EOF' > a.rs\nx\nEOF",
        "echo x | cat >> a.rs",
        "sed -i s/a/b/ a.rs",
        "sed -Ei s/a/b/ a.rs",
        "grep x a.rs",
        "cat $f",
        "cat *.rs",
        "cat missing.rs",
        "echo cat a.rs",
        "git log | head -5",
        "pushd src && cat a.rs",
        "cd - && cat a.rs",
    ] {
        assert_eq!(read(cmd), Vec::<Vec<String>>::new(), "{cmd}");
    }
    assert_eq!(read("cat a.rs > b.rs"), [["a.rs"]]);
}

#[test]
fn every_reader_is_in_the_read_category() {
    for prog in READERS {
        assert_eq!(crate::command_category::of(prog), "read", "{prog}");
    }
}

#[test]
fn keeps_two_months_and_leaves_other_files_alone() {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "2026-09.jsonl",
        "2026-10.jsonl",
        "2026-11.jsonl",
        "notes.jsonl",
    ] {
        std::fs::write(dir.path().join(name), "").unwrap();
    }
    append(dir.path(), 1_798_632_000, "{}\n"); // 2026-12-30
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["2026-11.jsonl", "2026-12.jsonl", "notes.jsonl"]);
}

#[test]
fn a_file_counts_once_per_command_and_cd_options_are_not_folders() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    for name in ["a", "b", "sub/c"] {
        std::fs::write(dir.path().join(name), "x").unwrap();
    }
    let read = |cmd: &str| -> Vec<String> {
        let base = format!("{}/", dir.path().display());
        files_read(cmd, dir.path())
            .into_iter()
            .flat_map(|(_, files)| files)
            .map(|f| f.replace('\\', "/").replace(&base.replace('\\', "/"), ""))
            .collect()
    };
    assert_eq!(read("cat a b a"), ["a", "b"]);
    for cd in ["cd sub", "cd -P sub", "cd -- sub", "cd -L -- sub"] {
        assert_eq!(read(&format!("{cd} && cat c")), ["sub/c"], "{cd}");
    }
}
