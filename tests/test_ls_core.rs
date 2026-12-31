//! Integration tests for the `ls` parse command - basic parsing, JSON output,
//! stats output, and raw vs reduced output size comparison tests.

use assert_cmd::Command;
use predicates::prelude::*;

// ============================================================
// Basic ls Parsing Tests
// ============================================================

#[test]
fn test_ls_simple() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\nREADME.md\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("src"))
        .stdout(predicate::str::contains("Cargo.toml"))
        .stdout(predicate::str::contains("README.md"));
}

#[test]
fn test_ls_long_format() {
    let input = "total 32\ndrwxr-xr-x   3 user group 4096 Jan 15 10:30 src\n-rw-r--r--   1 user group  128 Jan 15 10:32 Cargo.toml\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("src"))
        .stdout(predicate::str::contains("Cargo.toml"));
}

#[test]
fn test_ls_with_directories() {
    let input = "src\ntarget\nCargo.toml\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("src"))
        .stdout(predicate::str::contains("target"));
}

#[test]
fn test_ls_with_hidden() {
    let input = ".git\n.gitignore\nsrc\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains(".git"))
        .stdout(predicate::str::contains(".gitignore"));
}

// ============================================================
// JSON Output Format Tests
// ============================================================

#[test]
fn test_ls_json_is_valid() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let output = cmd
        .arg("--json")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8_lossy(&output);
    assert!(serde_json::from_str::<serde_json::Value>(&stdout).is_ok());
}

#[test]
fn test_ls_json_has_entries_field() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--json")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""entries"#));
}

#[test]
fn test_ls_json_has_files_field() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--json")
        .arg("parse")
        .arg("ls")
        .write_stdin("Cargo.toml\nREADME.md\n")
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""files"#));
}

#[test]
fn test_ls_json_has_directories_field() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--json")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\ntarget\n")
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""directories"#));
}

// ============================================================
// Stats Output Tests
// ============================================================

#[test]
fn test_ls_stats_shows_reducer() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--stats")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .stderr(predicate::str::contains("Reducer:"));
}

#[test]
fn test_ls_stats_shows_input_bytes() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--stats")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .stderr(predicate::str::contains("Input bytes:"));
}

#[test]
fn test_ls_stats_shows_output_bytes() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--stats")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .stderr(predicate::str::contains("Output bytes:"));
}

#[test]
fn test_ls_stats_shows_output_mode() {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("--stats")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .stderr(predicate::str::contains("Output mode:"));
}

// ============================================================
// Stats: Raw vs Reduced Output Size Comparison Tests
// ============================================================

#[test]
fn test_ls_stats_raw_output_same_size() {
    // When using --raw format with simple input (just filenames), input_bytes should equal output_bytes
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let output = cmd
        .arg("--stats")
        .arg("--raw")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\nREADME.md\n")
        .assert()
        .success()
        .get_output()
        .clone();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Parse input bytes and output bytes from stderr
    let input_bytes = extract_bytes(&stderr, "Input bytes:");
    let output_bytes = extract_bytes(&stderr, "Output bytes:");

    // For raw output with simple input (just filenames), input and output bytes should be equal
    // because raw format just outputs the filenames again
    assert_eq!(
        input_bytes, output_bytes,
        "Raw output should have same input and output bytes"
    );

    // Also verify stdout length matches
    assert_eq!(
        output_bytes,
        Some(stdout.len()),
        "Output bytes should match stdout length"
    );
}

#[test]
fn test_ls_stats_json_output_larger_than_raw() {
    // When using --json format, output_bytes should be larger than raw input_bytes
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let output = cmd
        .arg("--stats")
        .arg("--json")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .get_output()
        .clone();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Parse input bytes and output bytes from stderr
    let input_bytes = extract_bytes(&stderr, "Input bytes:");
    let output_bytes = extract_bytes(&stderr, "Output bytes:");

    // For JSON output, output should be larger than input (JSON adds metadata)
    assert!(
        output_bytes > input_bytes,
        "JSON output should be larger than raw input"
    );

    // Verify stdout length matches output bytes
    assert_eq!(
        output_bytes,
        Some(stdout.len()),
        "Output bytes should match stdout length"
    );
}

#[test]
fn test_ls_stats_compact_output_size() {
    // When using --compact format, verify proper byte counting
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let output = cmd
        .arg("--stats")
        .arg("--compact")
        .arg("parse")
        .arg("ls")
        .write_stdin("src\nCargo.toml\n")
        .assert()
        .success()
        .get_output()
        .clone();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Parse input bytes and output bytes from stderr
    let input_bytes = extract_bytes(&stderr, "Input bytes:");
    let output_bytes = extract_bytes(&stderr, "Output bytes:");

    // Both should be present and output bytes should match stdout length
    assert!(input_bytes.is_some(), "Should have input bytes");
    assert!(output_bytes.is_some(), "Should have output bytes");
    assert_eq!(
        output_bytes,
        Some(stdout.len()),
        "Output bytes should match stdout length"
    );
}

#[test]
fn test_ls_stats_long_format_comparison() {
    // Test with long format ls output - raw format extracts just filenames
    // so output will be smaller than input (strips metadata like permissions, size, dates)
    let input = "total 32\ndrwxr-xr-x   3 user group 4096 Jan 15 10:30 src\n-rw-r--r--   1 user group  128 Jan 15 10:32 Cargo.toml\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let output = cmd
        .arg("--stats")
        .arg("--raw")
        .arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .get_output()
        .clone();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Parse input bytes and output bytes from stderr
    let input_bytes = extract_bytes(&stderr, "Input bytes:");
    let output_bytes = extract_bytes(&stderr, "Output bytes:");

    // For long format input, raw output is smaller (extracts just filenames)
    // This demonstrates the reduction - metadata is stripped
    assert!(
        output_bytes < input_bytes,
        "Raw long format ls should have smaller output (just filenames)"
    );

    // Verify stdout contains the filenames
    assert!(stdout.contains("src"), "Output should contain 'src'");
    assert!(
        stdout.contains("Cargo.toml"),
        "Output should contain 'Cargo.toml'"
    );

    // Output bytes should match stdout length
    assert_eq!(
        output_bytes,
        Some(stdout.len()),
        "Output bytes should match stdout length"
    );
}

#[test]
fn test_ls_stats_long_format_json_larger() {
    // Test long format ls with JSON format - output should be larger due to JSON structure
    let input = "total 32\ndrwxr-xr-x   3 user group 4096 Jan 15 10:30 src\n-rw-r--r--   1 user group  128 Jan 15 10:32 Cargo.toml\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let output = cmd
        .arg("--stats")
        .arg("--json")
        .arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .get_output()
        .clone();

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    // Parse input bytes and output bytes from stderr
    let input_bytes = extract_bytes(&stderr, "Input bytes:");
    let output_bytes = extract_bytes(&stderr, "Output bytes:");

    // JSON output should be larger than raw input
    assert!(
        output_bytes > input_bytes,
        "JSON long format ls output should be larger than raw input"
    );
    assert_eq!(
        output_bytes,
        Some(stdout.len()),
        "Output bytes should match stdout length"
    );
}

// `ls -F`/`-p` classify markers are authoritative: an extensionless file
// with no marker is a file, not a directory.
#[test]
fn test_ls_classify_suffixes() {
    let input = "docs/\nempty_dir/\nsrc/\nlink.rs@\nempty_dir_marker\nrun.sh*\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("[2 files, 3 dirs, 1 symlinks]"))
        .stdout(predicate::str::contains("empty_dir_marker\n"))
        .stdout(predicate::str::contains("link.rs@"));
}

#[test]
fn test_ls_dash_p_markers() {
    let input = "docs/\nempty_dir/\nsrc/\nempty_dir_marker\nlink.rs\nrun.sh\n";
    let mut cmd = Command::cargo_bin("trs").unwrap();
    cmd.arg("parse")
        .arg("ls")
        .write_stdin(input)
        .assert()
        .success()
        .stdout(predicate::str::contains("[3 files, 3 dirs]"));
}

/// Helper function to extract byte count from stats output
fn extract_bytes(stderr: &str, prefix: &str) -> Option<usize> {
    for line in stderr.lines() {
        if line.contains(prefix) {
            // Extract the number after the prefix
            if let Some(pos) = line.find(prefix) {
                let after = &line[pos + prefix.len()..];
                if let Ok(bytes) = after.trim().parse::<usize>() {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn parse_ls(input: &str) -> String {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let out = cmd.args(["parse", "ls"]).write_stdin(input).output();
    String::from_utf8(out.unwrap().stdout).unwrap()
}

#[test]
fn a_long_listing_keeps_permissions_date_and_size() {
    let out = parse_ls(
        "total 8\n\
         drwxr-xr-x   3 u g 4096 Jan 15 10:30 .\n\
         -rw-------@  1 u g    2 Jan 15 10:31 secret\n\
         -rwxr-xr-x   1 u g 1.2K Jan 15 10:32 run.sh\n",
    );
    assert!(
        out.contains("secret  2B  -rw-------@  Jan 15 10:31\n"),
        "{out}"
    );
    assert!(
        out.contains("run.sh  1.2K  -rwxr-xr-x  Jan 15 10:32\n"),
        "{out}"
    );
    assert!(
        out.contains("[2 files; links, owner, group omitted]"),
        "{out}"
    );
}

#[test]
fn a_long_iso_listing_loses_no_entry() {
    let out = parse_ls("-rw-r--r-- 1 u g 12 2026-12-29 10:00 a b.txt\n");
    assert!(
        out.contains("a b.txt  12B  -rw-r--r--  2026-12-29 10:00\n"),
        "{out}"
    );
}

#[test]
fn a_short_listing_says_nothing_about_long_columns() {
    assert!(!parse_ls("src\nCargo.toml\n").contains("omitted"));
}

#[test]
fn what_most_rows_share_prints_once() {
    let out = parse_ls(
        "drwxr-xr-x 3 u g   96 Jan 15 10:30 sub\n\
         -rw-r--r-- 1 u g   10 Jan 15 10:30 a.rs\n\
         -rw-r--r-- 1 u g   10 Jan 15 10:30 b.rs\n\
         -rw-r--r-- 1 u g   10 Jan 15 10:30 c.rs\n\
         -rw------- 1 u g   10 Jan 15 10:30 key\n\
         -rw-r--r-- 1 u g   10 Jan 16 09:00 new.rs\n",
    );
    let expected = "unless shown: files -rw-r--r--, Jan 15 10:30\n\
         sub/  drwxr-xr-x\n\
         a.rs  10B\nb.rs  10B\nc.rs  10B\n\
         key  10B  -rw-------\n\
         new.rs  10B  Jan 16 09:00\n";
    assert!(out.starts_with(expected), "{out}");
}

#[test]
fn each_folder_keeps_its_own_files() {
    let out = parse_ls(
        "one:\ntotal 8\n-rw-r--r-- 1 u g 10 Jan 15 10:30 README.md\n\n\
         docs/empty:\ntotal 0\n\n\
         docs/two:\ntotal 8\n-rw-r--r-- 1 u g 20 Jan 15 10:31 README.md\n\n\
         last:\ntotal 0\n",
    );
    let expected = "one:\nREADME.md  10B  -rw-r--r--  Jan 15 10:30\n\
         docs/empty:\n\
         docs/two:\nREADME.md  20B  -rw-r--r--  Jan 15 10:31\n\
         last:\n[2 files;";
    assert!(out.starts_with(expected), "{out}");
}

#[test]
fn a_file_whose_name_ends_in_a_colon_is_not_a_folder() {
    let out =
        parse_ls("-rw-r--r-- 1 u g 10 Jan 15 10:30 a\n-rw-r--r-- 1 u g 10 Jan 15 10:30 odd:\n");
    assert!(out.contains("odd:  10B"), "{out}");
    assert!(out.contains("[2 files"), "{out}");
}

#[test]
fn a_device_keeps_its_numbers_and_its_date() {
    let out = parse_ls("crw-rw-rw- 1 root wheel 3, 2 Jan 15 10:30 null\n");
    assert!(
        out.contains("null  3, 2  crw-rw-rw-  Jan 15 10:30\n"),
        "{out}"
    );
    let out = parse_ls("crw-rw-rw- 1 root wheel 3, 2 2026-12-29 10:00 null\n");
    assert!(
        out.contains("null  3, 2  crw-rw-rw-  2026-12-29 10:00\n"),
        "{out}"
    );
}

#[test]
fn a_month_in_a_name_is_not_the_date() {
    let out = parse_ls("-rw-r--r-- 1 u g 12 2026-12-29 10:00 notes Jan 5 x.txt\n");
    assert!(out.contains("notes Jan 5 x.txt  12B"), "{out}");
}

/// A newline in a file name leaves a piece of it alone on a line.
#[test]
fn a_row_without_a_mode_does_not_pass_for_the_shared_one() {
    let row = |name| format!("-rw-r--r-- 1 u g 10 Jan 15 10:30 {name}\n");
    let same = ["a", "b", "c"].map(row).concat();
    let out = parse_ls(&format!(
        "{same}-rw------- 1 u g 10 Jan 15 10:30 key\nrest\n-rw-r--r--\n"
    ));
    assert!(out.contains("rest  ?  ?\n"), "{out}");
    assert!(out.contains("-rw-r--r--  ?  ?\n"), "{out}");
    assert!(out.contains("key  10B  -rw-------\n"), "{out}");
}
