use super::*;

fn ruled(rule: &str, cmd: &str) -> bool {
    names_ruled_file(cmd, Path::new("/repo"), [rule.to_string()].iter())
}

#[test]
fn a_file_rule_is_seen_in_every_spelling() {
    for cmd in [
        "wc -l .env",
        "wc -l ./.env",
        "wc -l '.env'",
        "wc -l /repo/.env",
        "cat sub/../.env",
        "git diff HEAD -- .env",
        "git show HEAD:.env",
        "git status && head -3 .env",
        "cd sub && cat ../.env",
        "cat .ENV",
    ] {
        assert!(ruled("Read(./.env)", cmd), "{cmd}");
        assert!(ruled("Read(**/.env)", cmd), "{cmd}");
        assert!(ruled("Read", cmd), "{cmd}");
    }
    for cmd in [
        "git status",
        "wc -l a.env.md",
        "cat env",
        "grep -rn .environment src",
    ] {
        assert!(!ruled("Read(./.env)", cmd), "{cmd}");
    }
}

#[test]
fn folder_and_wildcard_rules() {
    assert!(ruled("Read(./secrets/**)", "ls secrets"));
    assert!(ruled("Read(./secrets/**)", "cat secrets/a/b.pem"));
    assert!(ruled("Read(secrets/**/*.pem)", "cat secrets/b.pem"));
    assert!(ruled("Read(~/.ssh/**)", "cat ~/.ssh/id_rsa"));
    assert!(ruled("Read(//etc/**)", "wc -l /etc/passwd"));
    assert!(ruled("Read(.env.*)", "cat .env.local"));
    assert!(ruled("Edit(*.lock)", "git diff Cargo.lock"));
    assert!(!ruled("Read(./secrets/**)", "cat src/main.rs"));
    assert!(!ruled("Bash(cat:*)", "cat a"));
    assert!(!ruled("Read(!.env)", "cat .env"));
}

fn holds(cmd: &str) -> bool {
    let extra = [PathBuf::from("/other")];
    let place = Place {
        cwd: Path::new("/repo"),
        extra: &extra,
    };
    place.holds(cmd)
}

#[test]
fn a_command_inside_the_project_holds() {
    for cmd in [
        "git status",
        "cd /repo && git status",
        "cd . && git log",
        "cd sub && cargo test",
        "cd sub && wc -l a.txt",
        "cat /repo/src/a.rs | head -5",
        "grep -n '/api/v1' src/a.rs",
        "wc -l /other/a",
        "git log --grep=/x",
    ] {
        assert!(holds(cmd), "{cmd}");
    }
}

#[test]
fn leaving_the_project_or_git_after_cd_does_not() {
    for cmd in [
        "cd /etc && wc -l passwd",
        "cd .. && ls",
        "cd && ls",
        "cd - && ls",
        "cd $D && ls",
        "cd sub && git status",
        "cd sub && time git status",
        "wc -l /etc/passwd",
        "wc -l '/etc/passwd'",
        "cat ~/.aws/credentials",
        "cat $HOME/x",
        "cat ../x",
        "cd sub && wc -l ../a.txt",
        "diff a /etc/passwd",
        "grep -e x /etc/passwd",
        "git diff --no-index /etc/passwd a",
        "git status; cat /repository/x",
    ] {
        assert!(!holds(cmd), "{cmd}");
    }
}

#[cfg(unix)]
#[test]
fn a_folder_reached_through_a_link_is_the_same_folder() {
    let dir = tempfile::tempdir().unwrap();
    let place = Place {
        cwd: dir.path(),
        extra: &[],
    };
    let real = dir.path().canonicalize().unwrap();
    assert!(place.holds(&format!("wc -l '{}/new/a.txt'", real.display())));
    assert!(place.holds("wc -l new/deep/a.txt"));
}

#[test]
fn a_wildcard_may_name_a_ruled_file() {
    let dir = tempfile::tempdir().unwrap();
    let rules = ["Read(./.env)".to_string()];
    let ruled = |cmd: &str| names_ruled_file(cmd, dir.path(), rules.iter());
    for cmd in ["wc -l .en?", "wc -l .e*", "wc -l .en[v]", "wc -l {.env,a}"] {
        assert!(ruled(cmd), "{cmd}");
    }
    assert!(!ruled("git show HEAD@{1}"));
    let place = Place {
        cwd: dir.path(),
        extra: &[],
    };
    assert!(!place.holds("wc -l {a.txt,/etc/passwd}"));
    assert!(place.holds("wc -l *.txt"));
}

#[test]
fn every_file_program_stays_in_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let place = Place {
        cwd: dir.path(),
        extra: &[],
    };
    for cmd in [
        "sed -n 1,5p /etc/passwd",
        "sed 's/a/b/w /etc/x' a.txt",
        "sed 'r /etc/passwd' a.txt",
        "sed '1e id' a.txt",
        "sed -i '' 's/a/b/' a.txt",
        "awk 1 /etc/passwd",
        r#"awk '{print > "/etc/x"}' a.txt"#,
        r#"awk 'BEGIN{while((getline l < "/etc/passwd")) print l}' a.txt"#,
        "awk -f /etc/x a.txt",
        "awk -i lib '{print}' a.txt",
        "awk -l ext '{print}' a.txt",
        r#"awk -F : 'BEGIN{system("id")}' a.txt"#,
        r#"awk -v x=1 '{print | "sh"}' a.txt"#,
        r#"awk 'BEGIN{ARGV[1]="/etc/passwd"} 1' a.txt"#,
        "sed -l 5 'w /etc/x' a.txt",
        "sed -n 5p a.txt -e 'w /etc/x'",
        "sed -ne 'w x' a.txt",
        "stat /etc/passwd",
        "cp a.txt /etc/x",
        "cp -t/etc a.txt",
        "mkdir /etc/x",
        "touch ../../x",
        "tee /etc/x",
        "/bin/cat /etc/passwd",
        "cd .. && /usr/bin/git status",
        "cd /etc && stat passwd",
    ] {
        assert!(!place.holds(cmd), "{cmd}");
    }
    for cmd in [
        "sed -n 1,5p a.txt",
        "sed -n '/fn main/,/^}/p' src/main.rs",
        "sed -n '10,$p' a.txt",
        "sed 's/a/b/g; 3d' a.txt",
        "awk '{print $1}' a.txt",
        "awk -F: '{print $1}' a.txt",
        "sed -nE '/a|b/p' a.txt",
        "stat a.txt",
        "mkdir -p src/new",
        "npm run build",
        "docker exec app ls /app",
        "curl http://localhost:3000/api",
    ] {
        assert!(place.holds(cmd), "{cmd}");
    }
}

#[test]
fn only_a_script_that_cannot_be_read_is_reported() {
    for cmd in [
        "sed -e 's/a/b/' a.txt",
        "awk -- '{print $1}' a.txt",
        "awk -i lib '{print}' a.txt",
        "cat a.txt && LC_ALL=C sed 's/a/b/w out' a.txt",
    ] {
        assert!(has_unread_script(cmd), "{cmd}");
    }
    for cmd in [
        "sed -n 1,9p a.txt",
        "awk '{print $1}' a.txt",
        "git log --grep=sed",
    ] {
        assert!(!has_unread_script(cmd), "{cmd}");
    }
}
