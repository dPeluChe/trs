//! Whether the symlinks of a listing are broken. `ls` does not say it, so the
//! link is looked up on disk; a listing from elsewhere (stdin, ssh) stays unknown.

use super::super::types::{LsEntry, LsEntryType, LsOutput};
use std::path::{Path, PathBuf};

/// `operands` are the words `ls` was given: with one folder, no row names it.
pub(super) fn mark_broken(listing: &mut LsOutput, operands: &[String]) {
    let folders = &listing.folders;
    for entry in &mut listing.entries {
        if entry.entry_type != LsEntryType::Symlink {
            entry.is_broken_symlink = Some(false);
            continue;
        }
        let mut places: Vec<PathBuf> = match entry.folder {
            Some(at) => vec![PathBuf::from(&folders[at])],
            None => operands.iter().map(PathBuf::from).collect(),
        };
        places.push(PathBuf::new());
        entry.is_broken_symlink = places.iter().find_map(|dir| broken(dir, entry));
    }
}

/// None unless `dir` holds this very link: same name, same target.
fn broken(dir: &Path, entry: &LsEntry) -> Option<bool> {
    let link = dir.join(&entry.name);
    let target = std::fs::read_link(&link).ok()?;
    if target.as_os_str() != entry.symlink_target.as_deref()? {
        return None;
    }
    match std::fs::metadata(&link) {
        Ok(_) => Some(false),
        // Behind a locked folder the target may well exist.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => None,
        Err(_) => Some(true),
    }
}
