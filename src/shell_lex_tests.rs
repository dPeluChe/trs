use super::commands;

fn read(src: &str) -> Vec<String> {
    commands(src).iter().map(|c| c.join("|")).collect()
}

#[test]
fn separators_end_a_command_only_outside_quotes() {
    assert_eq!(
        read("a 1;b 2\nc && d || e | f & g"),
        ["a|1", "b|2", "c", "d", "e", "f", "g"]
    );
    assert_eq!(read(r#"a "x; y" 'p && q' r\;s"#), ["a|x; y|p && q|r;s"]);
    assert_eq!(read("a \\\n  b"), ["a|b"]);
    assert_eq!(read(r"a $'it\'s; b' c"), ["a|it's; b|c"]);
    assert_eq!(read("a '' b"), ["a||b"]);
}

#[test]
fn substitutions_and_subshells_are_commands_of_their_own() {
    assert_eq!(read("a $(b c) d"), ["b|c", "a|$|d"]);
    assert_eq!(read(r#"a "x $(b "c d") y""#), ["b|c d", "a|x $ y"]);
    assert_eq!(read("a `b c`"), ["b|c", "a|$"]);
    assert_eq!(read("(a; b) && c"), ["a", "b", "c"]);
}

#[test]
fn redirects_are_not_separators() {
    assert_eq!(read("a 2>&1 | b"), ["a", "b"]);
    assert_eq!(read("a &> f; b >> g"), ["a|f", "b|g"]);
    assert_eq!(read("a <<< word; b"), ["a|word", "b"]);
}

#[test]
fn heredoc_bodies_and_comments_are_not_commands() {
    assert_eq!(read("cat <<EOF > f\nx; y\nEOF\nb"), ["cat|f", "b"]);
    assert_eq!(read("cat <<-'E' && b\n\tx; y\n\tE\nc"), ["cat", "b", "c"]);
    assert_eq!(
        read("a -m \"$(cat <<'EOF'\nit's; x\n\nEOF\n)\" -z"),
        ["cat", "a|-m|$|-z"]
    );
    assert_eq!(read("a # b; c\nd#e"), ["a", "d#e"]);
}

#[test]
fn broken_or_hostile_text_ends_without_a_panic() {
    for src in ["a 'b", "a \"b $(c", "<<", "a <<", "\\", "$(", ")", "é\"ñ"] {
        commands(src);
    }
    for nested in ["$(", "(", "\"$(", "`"] {
        commands(&nested.repeat(200_000));
    }
}
