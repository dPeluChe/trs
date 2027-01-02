use std::path::{Component, Path, PathBuf};
use std::process::Command;

use super::format::{format_bytes, format_modified, format_tokens};
use super::meta;
use super::{IngestConfig, BYTES_PER_TOKEN};

/// Info for one listed digest, used to build the output.
struct ListEntry {
    owner: String,
    repo: String,
    size: u64,
    modified: String,
    digest_path: PathBuf,
}

/// List saved ingest digests.
pub fn list_ingests() {
    let Some(base) = ingest_store_dir() else {
        println!("No ingests found");
        println!("  storage: ~/.trs/ingest/");
        return;
    };

    if !base.exists() {
        println!("No ingests found");
        println!("  storage: ~/.trs/ingest/");
        println!("  run: trs ingest [path]");
        return;
    }

    let mut entries: Vec<ListEntry> = Vec::new();

    if let Ok(owners) = std::fs::read_dir(&base) {
        for owner_entry in owners.flatten() {
            if !owner_entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                // Legacy flat files -- treat as "local" owner
                let name = owner_entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".md") {
                    let size = owner_entry.metadata().map(|m| m.len()).unwrap_or(0);
                    let modified = format_modified(&owner_entry);
                    let repo = name.strip_suffix(".md").unwrap_or(&name).to_string();
                    entries.push(ListEntry {
                        owner: "local".to_string(),
                        repo,
                        size,
                        modified,
                        digest_path: owner_entry.path(),
                    });
                }
                continue;
            }
            let owner_name = owner_entry.file_name().to_string_lossy().to_string();
            if let Ok(files) = std::fs::read_dir(owner_entry.path()) {
                for file in files.flatten() {
                    let name = file.file_name().to_string_lossy().to_string();
                    if name.ends_with(".md") {
                        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
                        let modified = format_modified(&file);
                        let repo = name.strip_suffix(".md").unwrap_or(&name).to_string();
                        entries.push(ListEntry {
                            owner: owner_name.clone(),
                            repo,
                            size,
                            modified,
                            digest_path: file.path(),
                        });
                    }
                }
            }
        }
    }

    if entries.is_empty() {
        println!("No ingests found");
        println!("  run: trs ingest [path]");
        return;
    }

    entries.sort_by(|a, b| a.owner.cmp(&b.owner).then(a.repo.cmp(&b.repo)));

    println!("Saved digests ({}):\n", base.display());
    let mut current_owner = String::new();
    for e in &entries {
        if e.owner != current_owner {
            println!("{}:", e.owner);
            current_owner = e.owner.clone();
        }
        let meta = meta::load_meta(&e.digest_path);
        let tokens = meta
            .as_ref()
            .map(|m| m.tokens)
            .unwrap_or_else(|| (e.size as f64 / BYTES_PER_TOKEN) as usize);

        // Stale indicator: compare stored HEAD vs current HEAD (if project still exists)
        let stale = meta
            .as_ref()
            .and_then(|m| {
                let root = Path::new(&m.project_root);
                let sha = m.head_sha.as_deref()?;
                if !root.exists() {
                    return None;
                }
                meta::commits_since(root, sha)
            })
            .unwrap_or(0);

        let stale_str = if stale > 0 {
            format!("  ● {} commits behind", stale)
        } else {
            String::new()
        };

        let sha_str = meta
            .as_ref()
            .and_then(|m| m.head_sha.clone())
            .map(|s| format!(" @{}", s))
            .unwrap_or_default();

        println!(
            "  {}{}  ({}, {} tokens, {}){}",
            e.repo,
            sha_str,
            format_bytes(e.size as usize),
            format_tokens(tokens),
            e.modified,
            stale_str,
        );
    }
}

/// Read a saved digest by project name, `owner/repo`, or part of either.
/// If no name given, uses the current repo name.
pub fn read_digest(name: Option<&str>, project_path: &Path) -> Result<(), String> {
    let Some(base) = ingest_store_dir() else {
        return Err("No ingests found. Run: trs ingest [path]".to_string());
    };

    let (owner, repo) = get_repo_identity(project_path);
    let search = name.map_or_else(|| format!("{owner}/{repo}"), str::to_string);
    let saved = saved_digests(&base);
    let pick = |hit: &dyn Fn(&str, &str) -> bool| -> Vec<PathBuf> {
        saved
            .iter()
            .filter(|(full, stem, _)| hit(full, stem))
            .map(|(_, _, path)| path.clone())
            .collect()
    };

    // The closest kind of match wins, so `--read trs` is not ambiguous with a
    // saved `trs-web`, and never prints a project nobody named.
    let mut matches = pick(&|full, _| full == search);
    if matches.is_empty() {
        let wanted = name.unwrap_or(&repo);
        matches = pick(&|_, stem| stem == wanted);
    }
    if matches.is_empty() && name.is_some_and(|n| !n.is_empty()) {
        matches = pick(&|full, _| full.contains(&search));
    }

    match matches.as_slice() {
        [] => Err(format!(
            "No digest found for '{search}'. See: trs ingest --list"
        )),
        [digest] => {
            let content = std::fs::read_to_string(digest)
                .map_err(|e| format!("trs ingest: error reading {}: {e}", digest.display()))?;
            print!("{content}");
            Ok(())
        }
        many => {
            let hints: Vec<String> = many
                .iter()
                .map(|m| {
                    let rel = m.strip_prefix(&base).unwrap_or(m).to_string_lossy();
                    let rel = rel.replace('\\', "/");
                    format!("  trs ingest --read {}", rel.trim_end_matches(".md"))
                })
                .collect();
            Err(format!(
                "Multiple matches for '{search}'. Be more specific:\n{}",
                hints.join("\n")
            ))
        }
    }
}

/// Every saved digest as (`owner/repo`, `repo`, path); old flat files have no owner.
fn saved_digests(base: &Path) -> Vec<(String, String, PathBuf)> {
    let list = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    let mut saved = Vec::new();
    for entry in list(base) {
        let owner = entry.file_name().map(|n| n.to_string_lossy().to_string());
        let files = if entry.is_dir() {
            list(&entry)
        } else {
            vec![entry.clone()]
        };
        for path in files {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string());
            if let Some(stem) = name.as_deref().and_then(|n| n.strip_suffix(".md")) {
                let full = match &owner {
                    Some(owner) if entry.is_dir() => format!("{owner}/{stem}"),
                    _ => stem.to_string(),
                };
                saved.push((full, stem.to_string(), path));
            }
        }
    }
    saved.sort();
    saved
}

/// Get the base ingest storage directory: ~/.trs/ingest/
fn ingest_store_dir() -> Option<PathBuf> {
    Some(crate::tracker::trs_dir()?.join("ingest"))
}

/// Get owner/repo from git remote origin URL.
/// "git@github.com:dPeluChe/trs.git" -> ("dPeluChe", "trs")
/// "https://github.com/user/my-repo.git" -> ("user", "my-repo")
/// Fallback: parent folder name + folder name, also when the address has a name
/// that is not one folder: the remote of a repo is text that anybody can write.
pub(super) fn get_repo_identity(root: &Path) -> (String, String) {
    let remote = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());

    if let Some(url) = remote {
        // Parse SSH: "git@github.com:owner/repo.git"
        if let Some(path) = url.split(':').next_back() {
            let clean = path.trim_end_matches(".git");
            let parts: Vec<&str> = clean.split('/').collect();
            if parts.len() >= 2 {
                let owner = parts[parts.len() - 2].to_string();
                let repo = parts[parts.len() - 1].to_string();
                if is_plain_name(&owner) && is_plain_name(&repo) {
                    return (owner, repo);
                }
            }
        }
    }

    // Fallback: parent_dir/folder_name
    let canonical = resolved(root);
    let repo = canonical
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());
    let owner = canonical
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "local".to_string());
    (owner, repo)
}

/// One file or folder name, which cannot leave the store: not empty, `.` or `..`.
fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(only)), None) if only == name)
        && !name.contains(char::is_control)
}

/// `/var/x` and `/private/var/x` are one folder on macOS.
fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Save digest to ~/.trs/ingest/<owner>/<repo>.md (single file, overwrites)
/// Also cleans up old digest if repo moved to a different owner (e.g. added remote).
pub(super) fn save_to_store(content: &str, config: &IngestConfig) -> std::io::Result<String> {
    let base = ingest_store_dir()
        .ok_or_else(|| std::io::Error::other("no home directory for the digest store"))?;
    let (owner, repo) = get_repo_identity(&config.root);

    let owner_dir = base.join(&owner);
    crate::fs_atomic::private_dir(&owner_dir)?;

    let filename = format!("{}.md", repo);
    let filepath = owner_dir.join(&filename);

    // Clean up old digest under a different owner (e.g. repo got a remote)
    if let Ok(owners) = std::fs::read_dir(&base) {
        for old_owner in owners.flatten() {
            if !old_owner.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let old_owner_name = old_owner.file_name().to_string_lossy().to_string();
            if old_owner_name == owner {
                continue; // same owner, skip
            }
            let old_path = old_owner.path().join(&filename);
            // Another owner's repo with the same name is not this project moved.
            let same_project = meta::load_meta(&old_path)
                .is_some_and(|m| resolved(Path::new(&m.project_root)) == resolved(&config.root));
            if same_project {
                eprintln!(
                    "trs ingest: migrating {}/{} -> {}/{}",
                    old_owner_name, repo, owner, repo
                );
                // The new digest is written anyway, so a copy left behind is only old.
                if let Err(e) = std::fs::remove_file(&old_path) {
                    eprintln!("trs ingest: {} stays: {e}", old_path.display());
                }
                let _ = std::fs::remove_file(meta::meta_path_for(&old_path));
                // Remove empty owner dir
                if std::fs::read_dir(old_owner.path())
                    .map(|mut d| d.next().is_none())
                    .unwrap_or(false)
                {
                    let _ = std::fs::remove_dir(old_owner.path());
                }
            }
        }
    }

    std::fs::write(&filepath, content)?;
    Ok(filepath.to_string_lossy().to_string())
}

/// Get the digest file path for a project root (without creating it).
pub(super) fn digest_path_for(root: &Path) -> Option<PathBuf> {
    let base = ingest_store_dir()?;
    let (owner, repo) = get_repo_identity(root);
    Some(base.join(owner).join(format!("{}.md", repo)))
}

/// Get stored HEAD sha from the metadata sidecar of a project's digest.
pub(super) fn stored_head_for(root: &Path) -> Option<String> {
    let digest_path = digest_path_for(root)?;
    if !digest_path.exists() {
        return None;
    }
    meta::load_meta(&digest_path).and_then(|m| m.head_sha)
}
