use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{
    DigestFile, IngestConfig, IngestLevel, BYTES_PER_TOKEN, MAX_FILE_SIZE, SKIP_DIRS,
    SKIP_EXTENSIONS, SKIP_FILES,
};

use super::collect_compress::read_and_compress;
use crate::path_display::normalize;
use crate::router::handlers::common::readable;

/// Collect all eligible files from the project, or just `only`, and what could
/// not be read. Out of scope is pruned: exit 2 must mean wanted content is missing.
///
/// A link only adds a name to a file this walk takes. A repo can ship one that
/// points at the reader's keys, or at a file its `.gitignore` leaves out.
pub(super) fn collect_files(
    config: &IngestConfig,
    only: Option<&[String]>,
) -> (Vec<DigestFile>, Vec<String>) {
    let root = config.root.clone();
    let exclude: Vec<String> = config.exclude.iter().map(|ex| normalize(ex)).collect();
    let mut builder = ignore::WalkBuilder::new(&config.root);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(move |entry| {
            let name = entry.file_name().to_str().unwrap_or("");
            let rel_path = slash_path(&root, entry.path());
            entry.depth() == 0
                || !(SKIP_DIRS.contains(&name)
                    || exclude.iter().any(|ex| rel_path.contains(ex.as_str())))
        });

    let mut files: Vec<DigestFile> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let mut in_scope: HashSet<String> = HashSet::new();
    let mut links: Vec<(PathBuf, String)> = Vec::new();
    let wanted = |rel_path: &String| only.is_none_or(|changed| changed.contains(rel_path));

    for entry in builder.build() {
        let Some(entry) = readable(entry, &mut unread) else {
            continue;
        };
        let path = entry.path();
        let Some(kind) = entry.file_type().filter(|_| !skipped_by_name(path)) else {
            continue;
        };
        let rel_path = slash_path(&config.root, path);
        if kind.is_symlink() && entry.depth() > 0 {
            links.push((path.to_path_buf(), rel_path));
        } else if kind.is_file() && !too_large(path) {
            if wanted(&rel_path) {
                add_file(path, &rel_path, config.level, &mut files, &mut unread);
            }
            in_scope.insert(rel_path);
        }
    }

    let real_root = config
        .root
        .canonicalize()
        .unwrap_or_else(|_| config.root.clone());
    let mut outside: Vec<String> = Vec::new();
    for (path, rel_path) in links.into_iter().filter(|(_, rel)| wanted(rel)) {
        let Ok(target) = path.canonicalize() else {
            continue; // dangling
        };
        match target.strip_prefix(&real_root) {
            Ok(inside) if in_scope.contains(&normalize(&inside.to_string_lossy())) => {
                add_file(&path, &rel_path, config.level, &mut files, &mut unread);
            }
            Ok(_) => {}
            Err(_) => outside.push(rel_path),
        }
    }
    if !outside.is_empty() {
        eprintln!(
            "trs ingest: not read, links to outside the project: {}",
            crate::text_util::truncate_chars(&outside.join(", "), 200)
        );
    }

    // Sort: README first, then changed files, then by path
    let is_readme = |p: &str| {
        let lower = p.to_lowercase();
        lower == "readme.md" || lower == "readme" || lower == "readme.txt"
    };
    files.sort_by(|a, b| {
        is_readme(&b.rel_path)
            .cmp(&is_readme(&a.rel_path))
            .then(b.is_changed.cmp(&a.is_changed))
            .then(a.rel_path.cmp(&b.rel_path))
    });

    // Deduplicate: merge identical files into one entry with combined name
    // e.g. AGENTS.md + CLAUDE.md (same content) -> "AGENTS.md & CLAUDE.md"
    let mut seen: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    let mut to_remove: Vec<usize> = Vec::new();
    for i in 0..files.len() {
        if files[i].content.is_empty() || files[i].rel_path.is_empty() {
            continue;
        }
        let hash = files[i]
            .content
            .bytes()
            .fold(0u64, |acc, b| acc.wrapping_add(b as u64).wrapping_mul(31));
        if let Some(&original_idx) = seen.get(&hash) {
            // Merge name into original (max 2 names, then count)
            let dup_name = files[i].rel_path.clone();
            let current = &files[original_idx].rel_path;
            if !current.contains(" & ") {
                files[original_idx].rel_path = format!("{} & {}", current, dup_name);
            } else if !current.contains("(+") {
                files[original_idx].rel_path = format!("{} (+1 more)", current);
            } else {
                // Increment counter
                if let Some(start) = current.rfind("(+") {
                    if let Some(end) = current.rfind(" more)") {
                        if let Ok(n) = current[start + 2..end].parse::<usize>() {
                            let base = &current[..start];
                            files[original_idx].rel_path = format!("{}(+{} more)", base, n + 1);
                        }
                    }
                }
            }
            to_remove.push(i);
        } else {
            seen.insert(hash, i);
        }
    }
    // Remove duplicates in reverse order to preserve indices
    for &i in to_remove.iter().rev() {
        files.remove(i);
    }

    (files, unread)
}

fn skipped_by_name(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str());
    let name = path.file_name().and_then(|n| n.to_str());
    ext.is_some_and(|ext| SKIP_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        || name.is_some_and(|name| SKIP_FILES.contains(&name))
}

fn too_large(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_FILE_SIZE)
}

/// Read `path` into `files`, or note in `unread` why it could not be.
fn add_file(
    path: &Path,
    rel_path: &str,
    level: IngestLevel,
    files: &mut Vec<DigestFile>,
    unread: &mut Vec<String>,
) {
    match read_and_compress(path, level) {
        Ok(Some(result)) => files.push(DigestFile {
            rel_path: rel_path.to_string(),
            tokens: (result.content.len() as f64 / BYTES_PER_TOKEN) as usize,
            content: result.content,
            loc: result.loc,
            is_changed: false,
            raw_imports: result.raw_imports,
            module_doc: result.module_doc,
            symbols: result.symbols,
        }),
        Ok(None) => {}
        // Binary files, and ones deleted meanwhile, are not content.
        Err(e) if e.kind() == ErrorKind::InvalidData || !path.is_file() => {}
        Err(e) => unread.push(format!("{rel_path}: {e}")),
    }
}

/// `path` inside `root`, with `/` on every system: git prints its paths so.
fn slash_path(root: &Path, path: &Path) -> String {
    normalize(&path.strip_prefix(root).unwrap_or(path).to_string_lossy())
}

/// Get list of changed files from git. An error is git's own first line: a ref
/// it does not know must not read as "nothing changed".
pub(super) fn get_changed_files(root: &Path, since: Option<&str>) -> Result<Vec<String>, String> {
    // core.quotepath=false: otherwise non-ASCII paths come back C-quoted
    // ("pa\303\251th") and never match the walked rel_path in `only`.
    let args = if let Some(ref_spec) = since {
        vec![
            "-c",
            "core.quotepath=false",
            "diff",
            "--name-only",
            ref_spec,
            "--",
        ]
    } else {
        // Uncommitted changes (staged + unstaged + untracked)
        // (without -uall a new folder is one line, and its files match nothing)
        vec![
            "-c",
            "core.quotepath=false",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ]
    };

    let output = Command::new("git")
        .args(&args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("git did not run: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(stderr.lines().next().unwrap_or("git failed").to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let files: Vec<String> = if since.is_some() {
        // git diff --name-only output
        stdout
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    } else {
        // git status --porcelain: "XY path" where XY = 2 status chars + 1 space
        // DO NOT trim -- the leading space is part of the format (e.g. " M src/file.rs")
        stdout
            .lines()
            .filter_map(|l| {
                if l.len() > 3 {
                    let path = &l[3..];
                    if let Some(arrow) = path.find(" -> ") {
                        Some(path[arrow + 4..].to_string())
                    } else {
                        Some(path.to_string())
                    }
                } else {
                    None
                }
            })
            .collect()
    };

    Ok(files)
}

/// Apply token budget: prioritize changed files, truncate or drop large files.
pub(super) fn apply_budget(
    files: &mut Vec<DigestFile>,
    budget: usize,
    level: IngestLevel,
    root: &Path,
) {
    let total_tokens: usize = files.iter().map(|f| f.tokens).sum();

    if total_tokens <= budget {
        return; // Fits within budget
    }

    // Strategy: if over budget, re-compress large files aggressively
    if level != IngestLevel::Aggressive {
        for file in files.iter_mut() {
            if file.tokens > 500 && !file.is_changed {
                // Re-read with ABSOLUTE path from project root
                let path = root.join(&file.rel_path);
                if let Ok(Some(result)) = read_and_compress(&path, IngestLevel::Aggressive) {
                    file.content = result.content;
                    file.tokens = (file.content.len() as f64 / BYTES_PER_TOKEN) as usize;
                }
            }
        }
    }

    // If still over budget, truncate from the end (least important files)
    let mut used = 0usize;
    let mut keep_count = 0;
    for file in files.iter() {
        if used + file.tokens > budget {
            break;
        }
        used += file.tokens;
        keep_count += 1;
    }

    let dropped = files.len() - keep_count;
    files.truncate(keep_count);

    if dropped > 0 {
        // Add a note about dropped files
        let note = format!("<!-- {} files omitted to fit token budget -->", dropped);
        files.push(DigestFile {
            rel_path: String::new(),
            content: note,
            tokens: 10,
            loc: 0,
            is_changed: false,
            raw_imports: vec![],
            module_doc: None,
            symbols: vec![],
        });
    }
}
