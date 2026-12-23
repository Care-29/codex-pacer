//! Only for the explicit persistent fixture. Keep a single actor per saved
//! demo workspace, including across two "open -n" processes.
use std::{
    fs::{File, OpenOptions},
    io,
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawFd,
    },
    path::Path,
};
pub fn acquire(dir: &Path) -> io::Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("worker.lock"))?;
    let m = f.metadata()?;
    if !m.is_file() || m.nlink() != 1 {
        return Err(io::Error::other("unsafe fixture lock"));
    }
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::other("persistent demo is already running"));
    }
    Ok(f)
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
        std::fs::create_dir(&dir).unwrap();
        let a = acquire(&dir).unwrap();
        assert!(acquire(&dir).is_err());
        drop(a);
        drop(acquire(&dir).unwrap());
        std::fs::remove_file(dir.join("worker.lock")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
