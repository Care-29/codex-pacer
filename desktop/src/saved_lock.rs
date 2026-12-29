//! Keep a single actor per persistent private or demo
//! demo workspace, including across two "open -n" processes.
#[cfg(unix)]
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io,
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        io::AsRawFd,
    },
    path::Path,
};
#[cfg(unix)]
pub fn acquire(dir: &Path) -> io::Result<File> {
    // Acquire the actor lock before opening SQLite or applying migrations.
    if !dir.exists() {
        match DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    let meta = fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other("unsafe workspace directory"));
    }
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("worker.lock"))?;
    let m = f.metadata()?;
    if !m.is_file() || m.nlink() != 1 || m.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other("unsafe worker lock"));
    }
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::other("Pacer workspace is already running"));
    }
    Ok(f)
}
#[cfg(windows)]
pub fn acquire(dir: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    std::fs::create_dir_all(dir)?;
    if std::fs::symlink_metadata(dir)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(std::io::Error::other("unsafe workspace directory"));
    }
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(dir.join("worker.lock"))?;
    crate::windows::check_file(&file)?;
    Ok(file)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_saved_fixture_actor() {
        let dir = std::env::temp_dir().join(format!(
            "pacer-worker-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let a = acquire(&dir).unwrap();
        assert!(acquire(&dir).is_err());
        assert!(!dir.join("tasks.sqlite3").exists());
        drop(a);
        drop(acquire(&dir).unwrap());
        std::fs::remove_file(dir.join("worker.lock")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
