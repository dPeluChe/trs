use super::*;

#[test]
fn a_command_falls_in_the_category_of_what_it_does() {
    for (cmd, category) in [
        ("cat src/main.rs", "read"),
        ("sed -n 1,20p a.rs", "read"),
        ("rg -n foo src", "search"),
        ("ls -la", "search"),
        ("git status", "git"),
        ("gh pr view 12", "git"),
        ("cargo test --lib", "build"),
        ("npx tsc --noEmit", "build"),
        ("node -e 1", "script"),
        ("rm a.txt", "write"),
        ("curl -s https://x.dev", "network"),
        ("docker ps", "system"),
        ("env", "system"),
        ("frobnicate --now", "other"),
        ("", "other"),
    ] {
        assert_eq!(of(cmd), category, "{cmd}");
    }
}

#[test]
fn an_edit_in_place_is_a_write() {
    assert_eq!(of("sed -i s/a/b/ f"), "write");
    assert_eq!(of("sed -i.bak s/a/b/ f"), "write");
    assert_eq!(of("perl -i -pe s/a/b/ f"), "write");
    assert_eq!(of("perl -ne print f"), "script");
    for cmd in [
        "sed -Ei s/a/b/ f",
        "sed -ni.bak 1p f",
        "sed -si s/a/b/ f",
        "sed -E -i '' s/a/b/ f",
        "sed --in-place=.bak s/a/b/ f",
        "perl -pi -e s/a/b/ f",
        "perl -0pi -e s/a/b/ f",
        "perl -i.bak -ne print f",
    ] {
        assert_eq!(of(cmd), "write", "{cmd}");
    }
}

#[test]
fn an_i_that_is_not_the_flag_is_not_a_write() {
    for (cmd, category) in [
        ("sed -n 1p f", "read"),
        ("sed -e 's/i//' f", "read"),
        ("sed -es/i/o/ f", "read"),
        ("sed -f edit.sed f", "read"),
        ("sed -fi.sed f", "read"),
        ("perl -ne 'print if /i/' f", "script"),
        ("perl -Ilib run.pl", "script"),
        ("perl -MList::Util -e 1", "script"),
    ] {
        assert_eq!(of(cmd), category, "{cmd}");
    }
}

#[test]
fn a_wrapper_takes_the_category_of_what_it_runs() {
    for (cmd, category) in [
        ("timeout 60 cargo test", "build"),
        ("timeout -s KILL 5s git status", "git"),
        ("env RUST_LOG=1 cargo test", "build"),
        ("TRS_SKIP=1 git diff", "git"),
        ("/usr/bin/grep foo a", "search"),
        ("poetry run pytest -q", "build"),
        ("poetry run python manage.py", "script"),
        ("python3 -m pytest", "build"),
        ("python3 -m http.server", "script"),
        ("rtk proxy git diff", "git"),
        ("command -v gh", "other"),
    ] {
        assert_eq!(of(cmd), category, "{cmd}");
    }
}

#[test]
fn a_shell_script_takes_its_first_working_command() {
    for (cmd, category) in [
        ("bash -c cd /x && npm test", "build"),
        ("zsh -c nl -ba a.rs", "read"),
        ("sh -c echo hi", "script"),
        ("bash -c A=1 git status", "git"),
        ("bash scripts/test.sh", "script"),
        ("bash -c bash -c ls", "script"),
        ("timeout 9 bash -c grep x y", "search"),
    ] {
        assert_eq!(of(cmd), category, "{cmd}");
    }
}

#[test]
fn a_program_is_in_one_category_and_known_ones_have_one() {
    let mut seen = std::collections::HashSet::new();
    for (name, programs) in CATEGORIES {
        for p in *programs {
            assert!(seen.insert(p), "{p} is listed twice, again in {name}");
        }
    }
    let skipped = ["trs", "cd", "echo", "printf", "ollama"];
    for spec in crate::command_registry::REGISTRY {
        for name in spec.names.iter().filter(|n| !skipped.contains(n)) {
            assert_ne!(of(name), OTHER, "{name} has a registry row but no category");
        }
    }
}
