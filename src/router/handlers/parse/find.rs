use super::super::common::{CommandContext, CommandResult, CommandStats};
use super::super::types::*;
use super::ParseHandler;
use crate::OutputFormat;

/// Three tiers by result size, because what the caller needs changes with it:
///
/// - up to `CAP_TOTAL`: every name. A small find IS the answer.
/// - up to `COUNTS_ONLY_TOTAL`: `NAMES_PER_DIR` names per directory, then a
///   `+N more` marker.
/// - beyond that: directory + count, no names. At thousands of matches the
///   answer is *which directories matched and how heavily*; echoing every name
///   costs more context than the question was worth (field data: one find
///   emitted ~1.1 MB). Narrow the search to get names back.
const CAP_TOTAL: usize = 200;
const NAMES_PER_DIR: usize = 12;
const COUNTS_ONLY_TOTAL: usize = 1000;

impl ParseHandler {
    /// Handle the find subcommand.
    pub(crate) fn handle_find(
        file: &Option<std::path::PathBuf>,
        ctx: &CommandContext,
    ) -> CommandResult {
        // Read input from file or stdin
        let input = Self::read_input(file)?;

        // Parse the find output
        let find_output = Self::parse_find(&input)?;

        // Format output based on the requested format
        let output = Self::format_find(&find_output, ctx.format);

        // Print stats if requested
        if ctx.stats {
            let stats = CommandStats::new()
                .with_reducer("find")
                .with_output_mode(ctx.format)
                .with_input_bytes(input.len())
                .with_output_bytes(output.len())
                .with_items_processed(find_output.entries.len())
                .with_extra("Files", find_output.files.len().to_string())
                .with_extra("Directories", find_output.directories.len().to_string())
                .with_extra("Hidden", find_output.hidden.len().to_string());
            stats.print();
        }

        crate::parse_out::emit(&output);

        Ok(())
    }

    /// Parse find output into structured data.
    pub(crate) fn parse_find(input: &str) -> CommandResult<FindOutput> {
        let mut find_output = FindOutput::default();

        for line in input.lines() {
            let line = line.trim();

            // Skip empty lines
            if line.is_empty() {
                continue;
            }

            // Check for permission denied or other error messages
            // Format: "find: '/path': Permission denied"
            // or: "find: cannot open directory '/path': Permission denied"
            // or: "find: 'path': No such file or directory"
            if line.starts_with("find: ") && line.contains(':') {
                let error = Self::parse_find_error(line);
                find_output.errors.push(error);
                continue;
            }

            // Each line is a file path
            let path = line.to_string();
            let is_directory = path.ends_with('/');
            let is_hidden = path
                .split('/')
                .next_back()
                .map(|s| s.starts_with('.'))
                .unwrap_or(false);

            let entry = FindEntry {
                path: path.clone(),
                is_directory,
                is_hidden,
                extension: Self::extract_extension(&path),
                depth: Self::calculate_path_depth(&path),
            };

            find_output.entries.push(entry.clone());
            find_output.total_count += 1;

            if is_directory {
                find_output.directories.push(path.clone());
            } else {
                find_output.files.push(path.clone());
            }

            if is_hidden {
                find_output.hidden.push(path);
            }

            // Track extensions
            if let Some(ext) = &entry.extension {
                *find_output.extensions.entry(ext.clone()).or_insert(0) += 1;
            }
        }

        // Check if empty (considering both entries and errors)
        find_output.is_empty = find_output.entries.is_empty();

        Ok(find_output)
    }

    /// Parse a find error message.
    pub(crate) fn parse_find_error(line: &str) -> FindError {
        // Format: "find: '/path': Permission denied"
        // or: "find: cannot open directory '/path': Permission denied"
        // or: "find: 'path': No such file or directory"

        // Try to extract the path (usually in quotes)
        let path = if let Some(start) = line.find('\'') {
            if let Some(end) = line[start + 1..].find('\'') {
                line[start + 1..start + 1 + end].to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        FindError {
            path,
            message: line.to_string(),
        }
    }

    /// Extract file extension from path.
    pub(crate) fn extract_extension(path: &str) -> Option<String> {
        let filename = path.split('/').next_back()?;
        // Skip hidden files starting with . and files with no extension
        if filename.starts_with('.') {
            return None;
        }
        let dot_pos = filename.rfind('.')?;
        if dot_pos == 0 {
            return None;
        }
        Some(filename[dot_pos + 1..].to_lowercase())
    }

    /// Calculate the depth of a path (number of path separators).
    pub(crate) fn calculate_path_depth(path: &str) -> usize {
        path.matches('/').count()
    }

    /// Format find output for display.
    pub(crate) fn format_find(find_output: &FindOutput, format: OutputFormat) -> String {
        match format {
            OutputFormat::Json => Self::format_find_json(find_output),
            OutputFormat::Compact | OutputFormat::Agent => Self::format_find_compact(find_output),
            OutputFormat::Raw => Self::format_find_raw(find_output),
            OutputFormat::Csv | OutputFormat::Tsv => Self::format_find_compact(find_output),
        }
    }

    /// Format find output as JSON.
    pub(crate) fn format_find_json(find_output: &FindOutput) -> String {
        serde_json::json!({
            "is_empty": find_output.is_empty,
            "total_count": find_output.total_count,
            "entries": find_output.entries.iter().map(|e| serde_json::json!({
                "path": e.path,
                "is_directory": e.is_directory,
                "is_hidden": e.is_hidden,
                "extension": e.extension,
                "depth": e.depth,
            })).collect::<Vec<_>>(),
            "directories": find_output.directories,
            "files": find_output.files,
            "hidden": find_output.hidden,
            "extensions": find_output.extensions,
            "errors": find_output.errors.iter().map(|e| serde_json::json!({
                "path": e.path,
                "message": e.message,
            })).collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// Format find output in compact format.
    pub(crate) fn format_find_compact(find_output: &FindOutput) -> String {
        let mut output = String::new();

        if !find_output.errors.is_empty() {
            for error in &find_output.errors {
                output.push_str(&format!("error: {}\n", error.message));
            }
        }

        if find_output.is_empty && find_output.errors.is_empty() {
            output.push_str("(no results)\n");
            return output;
        }

        // Group by parent directory
        let mut groups: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for entry in &find_output.entries {
            let path = std::path::Path::new(&entry.path);
            let parent = path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| entry.path.clone());
            groups.entry(parent).or_default().push(name);
        }

        // Find common prefix to strip (e.g. "src/" when all paths start with "src/")
        let prefix = if groups.len() > 1 {
            let dirs: Vec<&str> = groups.keys().map(|s| s.as_str()).collect();
            common_path_prefix(&dirs)
        } else {
            String::new()
        };

        // Detect single extension (e.g. all .rs) to strip from filenames.
        // Only kick in when 2+ files share the extension — with a single
        // result, the extension is part of the unique identifier and
        // stripping it just loses information (`Cargo.toml` → `Cargo`).
        let single_ext = if find_output.extensions.len() == 1 && find_output.files.len() >= 2 {
            find_output.extensions.keys().next().cloned()
        } else {
            None
        };

        // Inline format: dir/ file1 file2 file3 ...
        for (dir, files) in &groups {
            let display_dir = if prefix.is_empty() {
                dir.clone()
            } else {
                dir.strip_prefix(&prefix).unwrap_or(dir).to_string()
            };

            // Strip common extension if all files share it
            let display_files: Vec<String> = if let Some(ref ext) = single_ext {
                let suffix = format!(".{}", ext);
                files
                    .iter()
                    .map(|f| f.strip_suffix(&suffix).unwrap_or(f).to_string())
                    .collect()
            } else {
                files.clone()
            };

            // See the tier constants: full names, capped names, or counts only.
            let total = find_output.total_count;
            let shown: Vec<String> = if total > COUNTS_ONLY_TOTAL {
                crate::parse_out::mark_dropped();
                vec![format!("({})", display_files.len())]
            } else if total > CAP_TOTAL && display_files.len() > NAMES_PER_DIR {
                let mut v: Vec<String> =
                    display_files.iter().take(NAMES_PER_DIR).cloned().collect();
                crate::parse_out::mark_dropped();
                v.push(format!("+{} more", display_files.len() - NAMES_PER_DIR));
                v
            } else {
                display_files
            };

            if display_dir.is_empty() {
                output.push_str(&format!("./ {}\n", shown.join(" ")));
            } else {
                output.push_str(&format!("{}/ {}\n", display_dir, shown.join(" ")));
            }
        }

        // Only add summary for large result sets (20+ entries)
        if find_output.total_count >= 20 {
            let dir_count = find_output.directories.len();
            let file_count = find_output.files.len();
            let mut summary_parts = Vec::new();
            if file_count > 0 {
                summary_parts.push(format!("{} files", file_count));
            }
            if dir_count > 0 {
                summary_parts.push(format!("{} dirs", dir_count));
            }
            if !find_output.extensions.is_empty() {
                let mut exts: Vec<_> = find_output.extensions.iter().collect();
                exts.sort_by(|a, b| b.1.cmp(a.1));
                let top: Vec<String> = exts
                    .iter()
                    .take(5)
                    .map(|(e, c)| format!(".{}({})", e, c))
                    .collect();
                summary_parts.push(top.join(" "));
            }
            output.push_str(&format!("[{}]\n", summary_parts.join(", ")));
        }

        output
    }

    /// Format find output as raw (just paths).
    pub(crate) fn format_find_raw(find_output: &FindOutput) -> String {
        let mut output = String::new();

        for entry in &find_output.entries {
            output.push_str(&format!("{}\n", entry.path));
        }

        output
    }
}

/// Find the common directory prefix among a list of paths.
/// Handles cases like ["src", "src/formatter", "src/router"] -> "src/"
fn common_path_prefix(paths: &[&str]) -> String {
    if paths.is_empty() {
        return String::new();
    }
    // Normalize: ensure all paths end with / for comparison
    let normalized: Vec<String> = paths
        .iter()
        .map(|p| {
            if p.contains('/') {
                p.to_string()
            } else {
                format!("{}/", p)
            }
        })
        .collect();
    let refs: Vec<&str> = normalized.iter().map(|s| s.as_str()).collect();

    let first = &refs[0];
    let mut prefix_end = 0;
    for (i, ch) in first.char_indices() {
        if ch == '/' {
            let candidate = &first[..=i];
            if refs.iter().all(|p| p.starts_with(candidate)) {
                prefix_end = i + 1;
            } else {
                break;
            }
        }
    }
    first[..prefix_end].to_string()
}
