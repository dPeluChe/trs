//! Every `trs <subcommand> --flag` that trs prints or documents must exist:
//! a hint that ends in "unexpected argument" is a promise broken.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

fn help(args: &[&str]) -> String {
    let out = assert_cmd::Command::cargo_bin("trs")
        .unwrap()
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Subcommands of trs that no program shares a name with, so a flag is always ours.
const OWN: [&str; 14] = [
    "init",
    "uninstall",
    "doctor",
    "debug-info",
    "output-saver",
    "upgrade",
    "stats",
    "report",
    "rewrite",
    "discover",
    "audit-docs",
    "ingest",
    "html2md",
    "txt2md",
];

#[test]
fn printed_and_documented_flags_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut sources = vec![root.join("README.md"), root.join("README.es.md")];
    sources.push(root.join("docs/index.html"));
    sources.push(root.join("docs/llms.txt"));
    files(&root.join("src"), "rs", &mut sources);
    files(&root.join("docs/features"), "md", &mut sources);
    files(&root.join("docs/support"), "md", &mut sources);

    let command = regex::Regex::new(&format!(r"\btrs ({})\b([^`\n|;&#]*)", OWN.join("|"))).unwrap();
    let flag = regex::Regex::new(r"(?:^|\s)(--[a-z][a-z-]+)").unwrap();
    let mut known: HashMap<String, String> = HashMap::new();
    let (mut seen, mut wrong) = (0, Vec::new());
    for path in sources {
        let text = std::fs::read_to_string(&path).unwrap();
        for c in command.captures_iter(&text) {
            let sub = c[1].to_string();
            let text = known
                .entry(sub.clone())
                .or_insert_with(|| match sub.as_str() {
                    // Its options belong to the two reports below it.
                    "report" => help(&["report", "coverage"]) + &help(&["report", "bug"]),
                    _ => help(&[&sub]),
                });
            for f in flag.captures_iter(&c[2]) {
                seen += 1;
                if !text.contains(&f[1]) {
                    wrong.push(format!("{}: trs {sub} {}", path.display(), &f[1]));
                }
            }
        }
    }
    assert!(
        seen > 100,
        "only {seen} flags read: the pattern no longer matches"
    );
    assert!(wrong.is_empty(), "no such flag:\n{}", wrong.join("\n"));
}
