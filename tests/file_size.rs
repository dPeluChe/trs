//! docs/CONVENTIONS.md: 500 lines at most per code file, as `wc -l` counts.

use std::path::{Path, PathBuf};

const LIMIT: usize = 500;

/// Longer on purpose. Remove a file from here when it is split.
const EXCEPTIONS: [(&str, &str); 1] = [(
    "docs/development/benchmarks/benchmark.sh",
    "a flat list of cases, one after the other, that share their counters",
)];

fn code_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if path.is_dir() {
            code_files(&path, out);
        } else if ["rs", "py", "sh", "ps1", "js", "ts"].contains(&kind) {
            out.push(path);
        }
    }
}

#[test]
fn no_code_file_is_over_the_limit() {
    let mut files = Vec::new();
    for dir in ["src", "tests", "scripts", "docs", "npm"] {
        code_files(Path::new(dir), &mut files);
    }
    assert!(files.len() > 300, "only {} files found", files.len());
    let mut long = Vec::new();
    for path in files {
        let name = path.to_string_lossy().replace('\\', "/");
        // tests/fixture_data holds other people's output, not our code.
        if name.contains("/fixture_data/") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let lines = bytes.iter().filter(|b| **b == b'\n').count();
        if lines > LIMIT {
            long.push((name, lines));
        }
    }
    let excepted: Vec<&str> = EXCEPTIONS.iter().map(|(name, _)| *name).collect();
    let found: Vec<&str> = long.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(found, excepted, "{long:?}");
}
