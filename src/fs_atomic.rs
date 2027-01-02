//! Writes for files a user also edits (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`):
//! never a half-written file, and never over text another writer just added.
//! And for files with the output of commands, which only their owner reads.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Replace `path` with `content` through a temp file in the same directory.
/// A symlinked file is written through, so the link survives.
pub(crate) fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let tmp = target.with_file_name(format!(".{name}.trs-tmp-{}", std::process::id()));
    fs::write(&tmp, content)?;
    if let Ok(meta) = fs::metadata(&target) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    fs::rename(&tmp, &target).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

/// `write_atomic`, but only if the file still holds `base`, the text the new
/// content was built from. Two `init` runs racing on one file would otherwise
/// each overwrite the other's read-modify-write.
/// `content` takes the line endings of `base`, so a CRLF file stays CRLF.
pub(crate) fn write_if_unchanged(path: &Path, base: &str, content: &str) -> io::Result<()> {
    if fs::read_to_string(path).is_ok_and(|now| now != base) {
        return Err(io::Error::other(format!(
            "{} changed while trs was updating it; nothing written, run the command again",
            path.display()
        )));
    }
    write_atomic(
        path,
        &crate::text_util::with_endings_of(base, content.to_string()),
    )
}

/// Create `path` or open it, for its owner only (0600) when it is new.
fn owner_only() -> fs::OpenOptions {
    let mut opts = fs::OpenOptions::new();
    opts.create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts
}

/// Open a file that only grows and only its owner reads: the command lines in it
/// can carry tokens.
pub(crate) fn append_private(path: &Path) -> io::Result<fs::File> {
    owner_only().append(true).open(path)
}

/// Write `content` to `path`, for its owner only (0600), also when the file was
/// there with other permissions.
pub(crate) fn write_private(path: &Path, content: &str) -> io::Result<()> {
    let mut file = owner_only().write(true).truncate(true).open(path)?;
    #[cfg(unix)]
    if file.metadata()?.is_file() {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(content.as_bytes())
}

/// `content` in a new file of the temporary folder, for its owner only, and gone
/// when dropped. The folder is shared on Linux: with a known name, another user
/// can leave a link there first.
pub(crate) fn private_temp(
    prefix: &str,
    suffix: &str,
    content: &str,
) -> io::Result<tempfile::TempPath> {
    let mut file = tempfile::Builder::new()
        .prefix(prefix)
        .suffix(suffix)
        .tempfile()?;
    file.write_all(content.as_bytes())?;
    Ok(file.into_temp_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_content_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("AGENTS.md");
        fs::write(&p, "old").unwrap();
        write_atomic(&p, "new").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "new");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn refuses_when_the_file_changed_since_it_was_read() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("CLAUDE.md");
        fs::write(&p, "mine, edited meanwhile").unwrap();
        let err = write_if_unchanged(&p, "what trs read", "block").unwrap_err();
        assert!(err.to_string().contains("changed while trs"));
        assert_eq!(fs::read_to_string(&p).unwrap(), "mine, edited meanwhile");
    }

    #[test]
    fn a_private_temp_is_a_file_of_its_own_and_does_not_stay() {
        let [one, two] = ["a", "b"].map(|text| private_temp("trs-test-", ".md", text).unwrap());
        assert_eq!(fs::read_to_string(&one).unwrap(), "a");
        assert_eq!(fs::read_to_string(&two).unwrap(), "b");
        #[cfg(unix)]
        assert_eq!(mode(&one), 0o600);
        let path = one.to_path_buf();
        drop(one);
        assert!(!path.exists());
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    #[test]
    fn a_report_over_a_file_others_could_read_is_private_too() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trs.txt");
        fs::write(&path, "an older and longer report").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&path, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(mode(&path), 0o600);
        write_private(Path::new("/dev/null"), "not a file").unwrap();
    }

    #[test]
    fn an_edit_keeps_the_files_line_endings() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("CLAUDE.md");
        fs::write(&p, "mine\r\n").unwrap();
        write_if_unchanged(&p, "mine\r\n", "mine\n@trs.md\n").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "mine\r\n@trs.md\r\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_is_written_through_and_stays_a_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("AGENTS.md");
        let link = dir.path().join("CLAUDE.md");
        fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_atomic(&link, "new").unwrap();
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    }
}
