//! Rendering for ls: the compact, JSON and raw shapes. Parsing lives in ls.rs; this file only turns a parsed LsOutput into text.

use std::collections::BTreeMap;

use super::super::types::*;
use super::ParseHandler;
use crate::OutputFormat;

/// The values most rows of a long listing share. They print once, on top, and
/// a row prints only what differs: `0600` and `0755` never look the same.
#[derive(Default)]
struct Common<'a> {
    modes: [Option<&'a str>; 3],
    modified: Option<&'a str>,
}

/// Fewer rows than this do not pay for the line on top.
const SHARED_BY: usize = 3;

fn most_frequent<'a>(values: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    let (value, count) = counts.into_iter().max_by_key(|(_, count)| *count)?;
    (count >= SHARED_BY).then_some(value)
}

/// The three groups of the compact shape, in print order.
fn group(e: &LsEntry) -> usize {
    match e.entry_type {
        LsEntryType::Directory => 0,
        LsEntryType::Symlink => 1,
        _ => 2,
    }
}

fn listed(e: &LsEntry) -> bool {
    !matches!(e.name.as_str(), "" | "." | "..")
}

impl<'a> Common<'a> {
    fn of(entries: &'a [LsEntry]) -> Self {
        let rows = || entries.iter().filter(|e| listed(e));
        let mode = |g| {
            let same = rows().filter(|e| group(e) == g);
            most_frequent(same.filter_map(|e| e.permissions.as_deref()))
        };
        Self {
            modes: [mode(0), mode(1), mode(2)],
            modified: most_frequent(rows().filter_map(|e| e.modified.as_deref())),
        }
    }

    fn legend(&self) -> Option<String> {
        let names = ["dirs", "symlinks", "files"];
        let modes = names.iter().zip(self.modes);
        let mut parts: Vec<String> = modes
            .filter_map(|(name, mode)| Some(format!("{name} {}", mode?)))
            .collect();
        parts.extend(self.modified.map(String::from));
        (!parts.is_empty()).then(|| format!("unless shown: {}", parts.join(", ")))
    }

    fn columns(&self, e: &LsEntry) -> String {
        // A row `ls` printed without the field must not pass for a shared one.
        let own = |value: &Option<String>, shared: Option<&str>| match value.as_deref() {
            None => shared.map(|_| "  ?".to_string()),
            value if value == shared => None,
            value => value.map(|v| format!("  {v}")),
        };
        let mode = own(&e.permissions, self.modes[group(e)]);
        let modified = own(&e.modified, self.modified);
        [mode, modified].into_iter().flatten().collect()
    }

    fn row(&self, e: &LsEntry) -> String {
        let columns = self.columns(e);
        match e.entry_type {
            LsEntryType::Directory => format!("{}/{columns}\n", e.name.trim_end_matches('/')),
            LsEntryType::Symlink => {
                let target = e.symlink_target.as_ref();
                let target = target.map_or(String::new(), |t| format!(" -> {t}"));
                let broken = match e.is_broken_symlink {
                    Some(true) => " [broken]",
                    _ => "",
                };
                format!("{}{target}{broken}{columns}\n", e.name)
            }
            _ => {
                let size = e.size.map(ParseHandler::format_human_size);
                let size = size.or_else(|| e.size_text.clone());
                let size = size.map_or(String::new(), |s| format!("  {s}"));
                format!("{}{size}{columns}\n", e.name)
            }
        }
    }
}

impl ParseHandler {
    /// Format ls output for display.
    pub(crate) fn format_ls(ls_output: &LsOutput, format: OutputFormat) -> String {
        match format {
            OutputFormat::Json => Self::format_ls_json(ls_output),
            OutputFormat::Compact | OutputFormat::Agent => Self::format_ls_compact(ls_output),
            OutputFormat::Raw => Self::format_ls_raw(ls_output),
            OutputFormat::Csv | OutputFormat::Tsv => Self::format_ls_compact(ls_output),
        }
    }
    /// Format ls output as JSON.
    pub(crate) fn format_ls_json(ls_output: &LsOutput) -> String {
        let json = serde_json::json!({
            "schema": {
                "version": "1.0.0",
                "type": "ls_output"
            },
            "is_empty": ls_output.is_empty,
            "entries": ls_output.entries.iter().map(|e| serde_json::json!({
                "name": e.name,
                "type": match e.entry_type {
                    LsEntryType::File => "file",
                    LsEntryType::Directory => "directory",
                    LsEntryType::Symlink => "symlink",
                    LsEntryType::BlockDevice => "block_device",
                    LsEntryType::CharDevice => "char_device",
                    LsEntryType::Socket => "socket",
                    LsEntryType::Pipe => "pipe",
                    LsEntryType::Other => "other",
                },
                "is_hidden": e.is_hidden,
                "is_generated": e.entry_type == LsEntryType::Directory && is_generated_directory(&e.name),
                "is_broken_symlink": e.is_broken_symlink,
                "permissions": e.permissions,
                "links": e.links,
                "owner": e.owner,
                "group": e.group,
                "modified": e.modified,
                "symlink_target": e.symlink_target,
                "folder": e.folder.map(|f| &ls_output.folders[f]),
            })).collect::<Vec<_>>(),
            "directories": ls_output.directories.iter().map(|e| &e.name).collect::<Vec<_>>(),
            "files": ls_output.files.iter().map(|e| &e.name).collect::<Vec<_>>(),
            "symlinks": ls_output.symlinks.iter().map(|e| {
                if let Some(ref target) = e.symlink_target {
                    format!("{} -> {}", e.name, target)
                } else {
                    e.name.clone()
                }
            }).collect::<Vec<_>>(),
            "broken_symlinks": ls_output.symlinks.iter().filter(|e| e.is_broken_symlink == Some(true)).map(|e| &e.name).collect::<Vec<_>>(),
            "hidden": ls_output.hidden.iter().map(|e| &e.name).collect::<Vec<_>>(),
            "generated": ls_output.generated.iter().map(|e| &e.name).collect::<Vec<_>>(),
            "errors": ls_output.errors.iter().map(|e| serde_json::json!({
                "path": e.path,
                "message": e.message,
            })).collect::<Vec<_>>(),
            "counts": {
                "total": ls_output.total_count,
                "directories": ls_output.directories.len(),
                "files": ls_output.files.len(),
                "symlinks": ls_output.symlinks.len(),
                "hidden": ls_output.hidden.len(),
                "generated": ls_output.generated.len(),
                "errors": ls_output.errors.len(),
            }
        });
        Self::json_to_string(json)
    }

    /// Format ls output in compact format.
    pub(crate) fn format_ls_compact(ls_output: &LsOutput) -> String {
        let mut output = String::new();

        // Show errors first (if any)
        if !ls_output.errors.is_empty() {
            for error in &ls_output.errors {
                output.push_str(&format!("error: {}\n", error.message));
            }
        }

        if ls_output.entries.is_empty() {
            if ls_output.errors.is_empty() {
                output.push_str("(empty)\n");
            }
            return output;
        }

        let common = Common::of(&ls_output.entries);
        if let Some(legend) = common.legend() {
            output.push_str(&format!("{legend}\n"));
        }
        let mut headers = ls_output.folders.iter();
        let mut opened = 0;
        for rows in ls_output.entries.chunk_by(|a, b| a.folder == b.folder) {
            // A folder with nothing to list still says that it was there.
            let up_to = rows[0].folder.map_or(0, |f| f + 1);
            for header in headers.by_ref().take(up_to - opened) {
                output.push_str(&format!("{header}:\n"));
            }
            opened = up_to;
            for g in 0..3 {
                for entry in rows.iter().filter(|e| group(e) == g && listed(e)) {
                    output.push_str(&common.row(entry));
                }
            }
        }
        for header in headers {
            output.push_str(&format!("{header}:\n"));
        }

        // Summary line
        let dir_count = ls_output.directories.iter().filter(|e| listed(e)).count();
        let file_count = ls_output.files.len();
        let sym_count = ls_output.symlinks.len();
        let mut summary_parts = Vec::new();
        if file_count > 0 {
            summary_parts.push(format!("{} files", file_count));
        }
        if dir_count > 0 {
            summary_parts.push(format!("{} dirs", dir_count));
        }
        if sym_count > 0 {
            summary_parts.push(format!("{} symlinks", sym_count));
        }
        if !ls_output.generated.is_empty() {
            summary_parts.push(format!("{} generated", ls_output.generated.len()));
        }
        let long = ls_output.entries.iter().any(|e| e.permissions.is_some());
        let omitted = if long {
            "; links, owner, group omitted"
        } else {
            ""
        };
        output.push_str(&format!("[{}{omitted}]\n", summary_parts.join(", ")));

        output
    }
    /// Format ls output as raw (just filenames).
    pub(crate) fn format_ls_raw(ls_output: &LsOutput) -> String {
        let mut output = String::new();

        for entry in &ls_output.entries {
            output.push_str(&format!("{}\n", entry.name));
        }

        output
    }
}
