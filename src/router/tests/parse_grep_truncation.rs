use super::*;

// ============================================================
// Grep Truncation Tests
// ============================================================

#[test]
fn test_parse_grep_truncation_fields_not_truncated() {
    // Small result set should not be truncated
    let input = "src/main.rs:42:fn main() {";
    let result = ParseHandler::parse_grep(input).unwrap();

    assert!(!result.is_truncated);
    assert_eq!(result.total_files, 1);
    assert_eq!(result.total_matches, 1);
    assert_eq!(result.files_shown, 1);
    assert_eq!(result.matches_shown, 1);
}

#[test]
fn test_truncate_grep_files() {
    // Create 60 files (exceeds DEFAULT_MAX_GREP_FILES = 50)
    let mut input = String::new();
    for i in 1..=60 {
        input.push_str(&format!("src/file{}.rs:{}:fn func() {{\n", i, i));
    }
    let mut result = ParseHandler::parse_grep(&input).unwrap();

    // Before truncation
    assert_eq!(result.total_files, 60);
    assert_eq!(result.files.len(), 60);

    // Apply truncation
    ParseHandler::truncate_grep(&mut result, 50, 20);

    // After truncation
    assert!(result.is_truncated);
    assert_eq!(result.files_shown, 50);
    assert_eq!(result.total_files, 60);
    assert_eq!(result.files.len(), 50);
}

#[test]
fn test_truncate_grep_matches_per_file() {
    // Create 1 file with 25 matches (exceeds DEFAULT_MAX_GREP_MATCHES_PER_FILE = 20)
    let mut input = String::new();
    for i in 1..=25 {
        input.push_str(&format!("src/main.rs:{}:fn func{}() {{\n", i, i));
    }
    let mut result = ParseHandler::parse_grep(&input).unwrap();

    // Before truncation
    assert_eq!(result.total_matches, 25);
    assert_eq!(result.files[0].matches.len(), 25);

    // Apply truncation
    ParseHandler::truncate_grep(&mut result, 50, 20);

    // After truncation
    assert!(result.is_truncated);
    assert_eq!(result.matches_shown, 20);
    assert_eq!(result.total_matches, 25);
    assert_eq!(result.files[0].matches.len(), 20);
}

#[test]
fn test_truncate_grep_both_limits() {
    // Create 60 files, each with 25 matches
    let mut input = String::new();
    for i in 1..=60 {
        for j in 1..=25 {
            input.push_str(&format!("src/file{}.rs:{}:fn func{}() {{\n", i, j, j));
        }
    }
    let mut result = ParseHandler::parse_grep(&input).unwrap();

    // Before truncation: 60 files * 25 matches = 1500 total matches
    assert_eq!(result.total_files, 60);
    assert_eq!(result.total_matches, 1500);

    // Apply truncation
    ParseHandler::truncate_grep(&mut result, 50, 20);

    // After truncation: 50 files * 20 matches = 1000 matches shown
    assert!(result.is_truncated);
    assert_eq!(result.files_shown, 50);
    assert_eq!(result.matches_shown, 1000);
    assert_eq!(result.files.len(), 50);
}

#[test]
fn test_format_grep_json_truncation_info() {
    // Create 60 files to trigger truncation
    let mut input = String::new();
    for i in 1..=60 {
        input.push_str(&format!("src/file{}.rs:{}:fn func() {{\n", i, i));
    }
    let mut result = ParseHandler::parse_grep(&input).unwrap();
    ParseHandler::truncate_grep(&mut result, 50, 20);

    let output = ParseHandler::format_grep(&result, OutputFormat::Json);
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(json["is_truncated"], true);
    assert_eq!(json["counts"]["total_files"], 60);
    assert_eq!(json["counts"]["files_shown"], 50);
}

#[test]
fn test_format_grep_compact_truncation_info() {
    // Create 60 files to trigger truncation
    let mut input = String::new();
    for i in 1..=60 {
        input.push_str(&format!("src/file{}.rs:{}:fn func() {{\n", i, i));
    }
    let mut result = ParseHandler::parse_grep(&input).unwrap();
    ParseHandler::truncate_grep(&mut result, 50, 20);

    let output = ParseHandler::format_grep(&result, OutputFormat::Compact);

    // Check for truncation indicators in compact output
    assert!(output.contains("truncated"));
    assert!(output.contains("50/60"));
    assert!(output.contains("10 more file"));
}

#[test]
fn test_format_grep_raw_truncation_info() {
    // Create 60 files to trigger truncation
    let mut input = String::new();
    for i in 1..=60 {
        input.push_str(&format!("src/file{}.rs:{}:fn func() {{\n", i, i));
    }
    let mut result = ParseHandler::parse_grep(&input).unwrap();
    ParseHandler::truncate_grep(&mut result, 50, 20);

    let output = ParseHandler::format_grep(&result, OutputFormat::Raw);

    // Check for truncation indicator in raw output
    assert!(output.contains("10 more file"));
}

#[test]
fn test_format_grep_json_no_truncation_when_within_limits() {
    // Small result set should not show truncation info
    let input = "src/main.rs:42:fn main() {\nsrc/main.rs:45:println!()";
    let mut result = ParseHandler::parse_grep(input).unwrap();
    ParseHandler::truncate_grep(&mut result, 50, 20);

    let output = ParseHandler::format_grep(&result, OutputFormat::Json);
    let json: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(json["is_truncated"], false);
    assert!(json["truncation"].is_null());
}

/// `grep ERROR app.log` prints no path: a date or a time is not one.
#[test]
fn a_timestamp_is_not_a_path_and_line() {
    for line in [
        "2026-12-09 10:00:00 ERROR worker 0",
        "2026-12-09T10:00:00Z ERROR worker 0",
        "10.0.0.1 - - [09/Dec/2026:10:00:00 +0000] \"GET / HTTP/1.1\" 500",
        "09-Dec-2026 10:00:00.123 SEVERE [main] x",
        "[10:00:00] build failed",
        "10:00:00 build failed",
    ] {
        assert!(ParseHandler::parse_grep_line(line).is_none(), "{line}");
    }
    let read = |line: &str| {
        let (path, m) = ParseHandler::parse_grep_line(line).unwrap();
        (path, m.line_number, m.line)
    };
    let text = "2026-12-09 10:00:00 ERROR x";
    let app = || "app.log".to_string();
    assert_eq!(read(&format!("app.log:{text}")), (app(), None, text.into()));
    assert_eq!(
        read(&format!("app.log:12:{text}")),
        (app(), Some(12), text.into())
    );
    assert_eq!(
        read(&format!("app.log-12-{text}")),
        (app(), Some(12), text.into())
    );
    assert_eq!(
        read("app.log:12:10:00:00 x"),
        (app(), Some(12), "10:00:00 x".into())
    );
}
