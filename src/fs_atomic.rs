//! Writes for files a user also edits (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`):
//! never a half-written file, and never over text another writer just added.
//! And for files with the output of commands, which only their owner reads.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// The text of a file the user also edits, empty when there is no file. One that
/// cannot be read (no permission, UTF-16 from PowerShell) is an error: taken for
/// empty, trs wrote its own text over it.
pub(crate) fn read_config(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Err(e) if crate::rewrite_rules::is_missing(&e) => Ok(String::new()),
        read => read.map_err(|e| format!("Cannot read {}, left as it is: {e}", path.display())),
    }
}

/// Replace `path` with `content` through a temp file in the same directory.
/// A symlinked file is written through, so the link survives.
pub(crate) fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let folder = target.parent().filter(|p| !p.as_os_str().is_empty());
    // A name nobody can guess: others may write in this folder.
    let prefix = format!(".{name}.trs-tmp-");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let mut file = builder.tempfile_in(folder.unwrap_or_else(|| Path::new(".")))?;
    file.write_all(content.as_bytes())?;
    if let Ok(meta) = fs::metadata(&target) {
        let _ = fs::set_permissions(file.path(), meta.permissions());
    }
    file.persist(&target)?;
    Ok(())
}

/// Create a folder of trs, and those above it that are missing, for their owner
/// only: the history and the digests say what the user works on.
pub(crate) fn private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// `write_atomic`, but only if the file still holds `base`, the text the new
/// content was built from. Two `init` runs racing on one file would otherwise
/// each overwrite the other's read-modify-write.
/// `content` takes the line endings of `base`, so a CRLF file stays CRLF.
pub(crate) fn write_if_unchanged(path: &Path, base: &str, content: &str) -> io::Result<()> {
    let now = read_config(path).map_err(io::Error::other)?;
    if now != base && path.exists() {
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
    fn a_file_that_is_not_text_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("CLAUDE.md");
        assert_eq!(read_config(&p).unwrap(), "");
        fs::write(&p, b"espa\xf1ol").unwrap();
        assert!(read_config(&p).unwrap_err().contains("left as it is"));
        write_if_unchanged(&p, "", "new").unwrap_err();
        assert_eq!(fs::read(&p).unwrap(), b"espa\xf1ol");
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

    #[cfg(unix)]
    #[test]
    fn a_new_file_gets_the_usual_permissions_and_an_old_one_keeps_its_own() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = tempfile::tempdir().unwrap();
        let (usual, new) = (dir.path().join("usual"), dir.path().join("new"));
        fs::write(&usual, "").unwrap();
        write_atomic(&new, "a").unwrap();
        assert_eq!(mode(&new), mode(&usual));
        fs::set_permissions(&new, fs::Permissions::from_mode(0o640)).unwrap();
        write_atomic(&new, "b").unwrap();
        assert_eq!(mode(&new), 0o640);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_of_trs_is_for_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (trs, reads) = (dir.path().join("trs"), dir.path().join("trs/reads"));
        private_dir(&reads).unwrap();
        private_dir(&reads).unwrap();
        for dir in [trs, reads] {
            let mode = fs::metadata(&dir).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{dir:?}");
        }
    }
}
