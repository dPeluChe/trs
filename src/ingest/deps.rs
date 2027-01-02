//! Dependency graph builder for project digests.
//!
//! Extracts import/use statements from source files, resolves them to project-internal
//! files, and builds a graph used to surface architectural context in the digest header.

use std::collections::HashMap;
use std::path::Path;

use super::DigestFile;

/// Project-internal dependency graph.
pub(super) struct DepGraph {
    /// file rel_path → files it imports (project-internal only)
    pub edges: HashMap<String, Vec<String>>,
    /// file rel_path → files that import it (reverse index)
    pub imported_by: HashMap<String, Vec<String>>,
}

impl DepGraph {
    /// Files sorted by how many other files import them, descending.
    pub fn top_central(&self, n: usize) -> Vec<(&str, &Vec<String>)> {
        let mut entries: Vec<(&str, &Vec<String>)> = self
            .imported_by
            .iter()
            .filter(|(_, importers)| !importers.is_empty())
            .map(|(f, importers)| (f.as_str(), importers))
            .collect();
        entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(b.0)));
        entries.into_iter().take(n).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.imported_by.is_empty()
    }
}

/// Build the dependency graph from collected digest files.
pub(super) fn build_dep_graph(files: &[DigestFile]) -> DepGraph {
    // Fast lookup: module stem → list of rel_paths with that stem
    let mut stem_index: HashMap<String, Vec<&str>> = HashMap::new();
    for file in files {
        if file.rel_path.is_empty() {
            continue;
        }
        let path = Path::new(&file.rel_path);
        // Index by file stem (e.g. "config" for "src/config.rs")
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            stem_index
                .entry(stem.to_lowercase())
                .or_default()
                .push(&file.rel_path);
        }
        // Also index "mod" files by their parent dir name (e.g. "ingest" for "src/ingest/mod.rs")
        if path.file_stem().and_then(|s| s.to_str()) == Some("mod") {
            if let Some(parent_stem) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
            {
                stem_index
                    .entry(parent_stem.to_lowercase())
                    .or_default()
                    .push(&file.rel_path);
            }
        }
        // Index by index.ts/index.js parent dir too
        if matches!(path.file_stem().and_then(|s| s.to_str()), Some("index")) {
            if let Some(parent_stem) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
            {
                stem_index
                    .entry(parent_stem.to_lowercase())
                    .or_default()
                    .push(&file.rel_path);
            }
        }
    }

    let bare: Vec<String> = files.iter().map(|f| without_ext(&f.rel_path)).collect();
    let paths = PathIndex::new(files, &bare);

    let mut edges: HashMap<String, Vec<String>> = HashMap::new();
    let mut imported_by: HashMap<String, Vec<String>> = HashMap::new();

    for file in files {
        if file.rel_path.is_empty() || file.raw_imports.is_empty() {
            continue;
        }

        let resolved = resolve_imports(&file.raw_imports, &file.rel_path, &stem_index, &paths);

        for dep in &resolved {
            imported_by
                .entry(dep.clone())
                .or_default()
                .push(file.rel_path.clone());
        }
        if !resolved.is_empty() {
            edges.insert(file.rel_path.clone(), resolved);
        }
    }

    DepGraph { edges, imported_by }
}

fn without_ext(path: &str) -> String {
    Path::new(path)
        .with_extension("")
        .to_string_lossy()
        .into_owned()
}

/// Where each way to name a file leads, so an import is a lookup and not a walk
/// over every path: in a big repo that took 25 of 26 seconds. The number is the place
/// in the list of files; when several match, the first one wins.
struct PathIndex<'a> {
    paths: Vec<&'a str>,
    exact: HashMap<&'a str, usize>,
    bare: HashMap<&'a str, usize>,
    /// `lib/cn` and `cn` for `web/lib/cn.ts`. Here the shortest path wins.
    endings: HashMap<&'a str, usize>,
    /// The same for the folder of each file.
    folders: HashMap<&'a str, usize>,
}

/// `a/b/c`, `b/c` and `c`.
fn endings(path: &str) -> impl Iterator<Item = &str> {
    std::iter::once(path).chain(path.match_indices('/').map(|(i, _)| &path[i + 1..]))
}

impl<'a> PathIndex<'a> {
    fn new(files: &'a [DigestFile], bare: &'a [String]) -> Self {
        let mut index = PathIndex {
            paths: files.iter().map(|f| f.rel_path.as_str()).collect(),
            exact: HashMap::new(),
            bare: HashMap::new(),
            endings: HashMap::new(),
            folders: HashMap::new(),
        };
        for (at, bare) in bare.iter().enumerate() {
            let path = index.paths[at];
            index.exact.entry(path).or_insert(at);
            index.bare.entry(bare).or_insert(at);
            for ending in endings(bare) {
                let best = index.endings.entry(ending).or_insert(at);
                if path.len() < index.paths[*best].len() {
                    *best = at;
                }
            }
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            for ending in endings(folder) {
                index.folders.entry(ending).or_insert(at);
            }
        }
        index
    }

    fn path(&self, at: Option<&usize>) -> Option<String> {
        at.map(|&at| self.paths[at].to_string())
    }
}

/// Resolve raw import tokens to actual project file rel_paths.
fn resolve_imports(
    raw: &[String],
    importer: &str,
    stem_index: &HashMap<String, Vec<&str>>,
    paths: &PathIndex,
) -> Vec<String> {
    let importer_dir = Path::new(importer)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut resolved = Vec::new();

    for import in raw {
        let found =
            if import.starts_with("./") || import.starts_with("../") || import.starts_with("@/") {
                // Relative/alias path resolution (TS/Go relative, @/ Next.js/Vite aliases)
                resolve_relative(import, &importer_dir, paths)
            } else if import.contains('/') {
                // Module-path import (Go: github.com/owner/repo/pkg/foo)
                // Try to match by the last 1-2 path components against project files
                resolve_module_path(import, paths)
            } else {
                // Short name (Rust `use crate::X`, Python `from .X import`)
                resolve_by_stem(import, stem_index)
            };

        if let Some(dep) = found {
            if dep != importer {
                resolved.push(dep);
            }
        }
    }

    resolved.sort();
    resolved.dedup();
    resolved
}

fn resolve_relative(import: &str, importer_dir: &str, paths: &PathIndex) -> Option<String> {
    // @/ alias (Next.js, Vite, etc.) — strip prefix and match by path suffix
    if let Some(alias_path) = import.strip_prefix("@/") {
        return resolve_by_suffix(alias_path, paths);
    }
    let normalized = normalize_path(importer_dir, import);
    let index_file = format!("{normalized}/index");
    let found = [
        paths.exact.get(normalized.as_str()),
        paths.bare.get(normalized.as_str()),
        // './router' → 'src/router/index.ts'
        paths.bare.get(index_file.as_str()),
    ];
    paths.path(found.into_iter().flatten().min())
}

/// Resolve an alias path like `lib/cn` by finding any project file whose
/// path ends with that suffix (e.g. `packages/web/src/lib/cn.ts`).
fn resolve_by_suffix(suffix: &str, paths: &PathIndex) -> Option<String> {
    paths.path(paths.endings.get(without_ext(suffix).as_str()))
}

fn resolve_by_stem(name: &str, stem_index: &HashMap<String, Vec<&str>>) -> Option<String> {
    // Try lowercase stem match
    let candidates = stem_index.get(&name.to_lowercase())?;
    // Prefer src/ files, then first match
    candidates
        .iter()
        .find(|p| p.starts_with("src/"))
        .or_else(|| candidates.first())
        .map(|p| p.to_string())
}

/// Resolve a Go module-path import to a project file.
/// Tries matching the last 2 components, then last 1 component.
/// e.g. `github.com/owner/repo/internal/agent` → find file in `internal/agent/`
fn resolve_module_path(import: &str, paths: &PathIndex) -> Option<String> {
    let parts: Vec<&str> = import.split('/').collect();
    // Try last 2 components first (e.g. "internal/agent"), then last 1 ("agent")
    [2usize, 1]
        .into_iter()
        .filter(|&n| parts.len() >= n)
        .find_map(|n| {
            let suffix = parts[parts.len() - n..].join("/");
            resolve_by_suffix(&suffix, paths)
                .or_else(|| paths.path(paths.folders.get(suffix.as_str())))
        })
}

fn normalize_path(base: &str, import: &str) -> String {
    let mut parts: Vec<&str> = if base.is_empty() {
        vec![]
    } else {
        base.split('/').collect()
    };
    for segment in import.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Compact summary for injection into the digest header.
/// Only shown when ≥2 files are imported by ≥2 others.
pub(super) fn format_dep_summary(graph: &DepGraph) -> String {
    let top = graph.top_central(5);
    // Skip if nothing meaningful
    if top.is_empty() || top[0].1.len() < 2 {
        return String::new();
    }

    // Collect all rel_paths that will be displayed (both as targets and importers)
    // to decide when we need parent dir context for disambiguation
    let importers = top
        .iter()
        .flat_map(|(_, imp)| imp.iter().map(String::as_str));
    let all_display = name_counts(top.iter().map(|(f, _)| *f).chain(importers));

    let mut out = String::from("## Key Dependencies\n\n");
    for (file, importers) in &top {
        if importers.len() < 2 {
            break;
        } // stop at singletons
        let file_label = short_label(file, &all_display);
        let n = importers.len();
        let shown: Vec<String> = importers
            .iter()
            .take(4)
            .map(|s| short_label(s, &all_display))
            .collect();
        if n > 4 {
            out.push_str(&format!(
                "  {} ← {} (+{})\n",
                file_label,
                shown.join(", "),
                n - 4
            ));
        } else {
            out.push_str(&format!("  {} ← {}\n", file_label, shown.join(", ")));
        }
    }
    out.push('\n');
    out
}

fn file_name(path: &str) -> Option<&str> {
    Path::new(path).file_name().and_then(|n| n.to_str())
}

/// How many of `paths` have each file name.
fn name_counts<'a>(paths: impl Iterator<Item = &'a str>) -> HashMap<&'a str, usize> {
    let mut counts = HashMap::new();
    for name in paths.filter_map(file_name) {
        *counts.entry(name).or_insert(0) += 1;
    }
    counts
}

/// Return "filename" if unique among the paths shown, else "parent/filename".
fn short_label(rel_path: &str, counts: &HashMap<&str, usize>) -> String {
    let filename = file_name(rel_path).unwrap_or(rel_path);
    if counts.get(filename).is_none_or(|&n| n <= 1) {
        return filename.to_string();
    }
    // Show parent dir for context
    let parent = Path::new(rel_path)
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str());
    match parent {
        Some(p) if !p.is_empty() => format!("{}/{}", p, filename),
        _ => rel_path.to_string(),
    }
}

/// Full dependency graph output for `--deps` mode (no file content).
pub(super) fn format_dep_full(graph: &DepGraph, project_name: &str) -> String {
    let mut out = format!("# {}: import graph\n\n", project_name);

    // Build full path list for disambiguation
    let all_paths = name_counts(
        graph
            .imported_by
            .keys()
            .chain(graph.edges.keys())
            .map(String::as_str),
    );

    let top = graph.top_central(30);
    if !top.is_empty() {
        out.push_str("## Most imported\n\n");
        for (file, importers) in &top {
            let n = importers.len();
            let file_label = short_label(file, &all_paths);
            let shown: Vec<String> = importers
                .iter()
                .take(5)
                .map(|s| short_label(s, &all_paths))
                .collect();
            if n > 5 {
                out.push_str(&format!(
                    "{} ({} files)\n  ← {}, +{} more\n",
                    file_label,
                    n,
                    shown.join(", "),
                    n - 5
                ));
            } else {
                out.push_str(&format!(
                    "{} ({} file{})\n  ← {}\n",
                    file_label,
                    n,
                    if n == 1 { "" } else { "s" },
                    shown.join(", ")
                ));
            }
        }
        out.push('\n');
    }

    // Full adjacency list — only files that import something
    let mut all_importers: Vec<(&String, &Vec<String>)> = graph.edges.iter().collect();
    all_importers.sort_by_key(|(k, _)| k.as_str());

    if !all_importers.is_empty() {
        out.push_str("## All imports\n\n");
        for (file, deps) in all_importers {
            if deps.is_empty() {
                continue;
            }
            let shown: Vec<String> = deps.iter().map(|d| short_label(d, &all_paths)).collect();
            out.push_str(&format!("{} → {}\n", file, shown.join(", ")));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_path() {
        assert_eq!(
            normalize_path("src/ingest", "./format"),
            "src/ingest/format"
        );
        assert_eq!(normalize_path("src/ingest", "../router"), "src/router");
        assert_eq!(normalize_path("", "./foo"), "foo");
    }

    #[test]
    fn test_build_dep_graph_empty() {
        let files: Vec<DigestFile> = vec![];
        let graph = build_dep_graph(&files);
        assert!(graph.is_empty());
    }

    #[test]
    fn test_dep_summary_skips_singletons() {
        // A file imported by only 1 other file should not appear in summary
        let graph = DepGraph {
            edges: HashMap::new(),
            imported_by: {
                let mut m = HashMap::new();
                m.insert("src/utils.rs".to_string(), vec!["src/main.rs".to_string()]);
                m
            },
        };
        let summary = format_dep_summary(&graph);
        assert!(
            summary.is_empty(),
            "Singleton should be excluded from summary"
        );
    }

    fn deps_of(paths: &[&str], import: &str) -> Vec<String> {
        let files: Vec<DigestFile> = paths
            .iter()
            .enumerate()
            .map(|(i, path)| DigestFile {
                rel_path: path.to_string(),
                raw_imports: (i == 0).then(|| import.to_string()).into_iter().collect(),
                ..Default::default()
            })
            .collect();
        build_dep_graph(&files)
            .edges
            .remove(paths[0])
            .unwrap_or_default()
    }

    #[test]
    fn an_import_resolves_to_the_same_file_in_every_form() {
        let paths = [
            "web/src/app.ts",
            "web/src/lib/cn.ts",
            "web/src/router/index.ts",
            "lib/cn.ts",
            "go/internal/agent/run.go",
            "go/internal/agent/stop.go",
            "web/src/mylib/cn.ts",
        ];
        for (import, found) in [
            ("./lib/cn", Some("web/src/lib/cn.ts")),
            ("./lib/cn.ts", Some("web/src/lib/cn.ts")),
            ("./router", Some("web/src/router/index.ts")),
            ("../../lib/cn", Some("lib/cn.ts")),
            ("@/lib/cn", Some("lib/cn.ts")),
            ("@/src/lib/cn", Some("web/src/lib/cn.ts")),
            (
                "github.com/o/r/internal/agent",
                Some("go/internal/agent/run.go"),
            ),
            ("github.com/o/r/internal/none", None),
            ("./none", None),
        ] {
            let found: Vec<String> = found.map(String::from).into_iter().collect();
            assert_eq!(deps_of(&paths, import), found, "{import}");
        }
    }
}
