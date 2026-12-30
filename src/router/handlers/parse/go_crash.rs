//! The cause of a `go test` package that died with no `--- FAIL`.

/// At most three lines: the panic, the test that was running, and the first
/// source line outside Go's own code. With no panic, the last lines printed.
pub(super) fn cause(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with("exit status "))
        .collect();
    let is_panic = |l: &&&str| l.starts_with("panic: ") || l.starts_with("fatal error: ");
    let Some(panic) = lines.iter().find(is_panic) else {
        return lines[lines.len().saturating_sub(3)..].join("\n");
    };
    let mut out = vec![*panic];
    out.extend(
        lines
            .iter()
            .skip_while(|l| **l != "running tests:")
            .nth(1)
            .copied(),
    );
    out.extend(lines.iter().find_map(|l| own_source_line(l)));
    out.join("\n")
}

/// `/src/pkg/a_test.go:8` out of `/src/pkg/a_test.go:8 +0x34`.
fn own_source_line(line: &str) -> Option<&str> {
    let at = line.split(" +0x").next()?;
    let (file, number) = at.rsplit_once(':')?;
    let own = file.ends_with(".go")
        && file != "_testmain.go"
        // A project may live in `~/src/testing/`; Go's own tests never run here.
        && (file.ends_with("_test.go")
            || !["/runtime/", "/testing/", "/time/", "/internal/"]
            .iter()
            .any(|dir| file.contains(&format!("/src{dir}"))));
    (own && number.bytes().all(|b| b.is_ascii_digit())).then_some(at)
}
