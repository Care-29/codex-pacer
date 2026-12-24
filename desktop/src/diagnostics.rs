//! Only fixed stages and allowlisted causes may reach the private local log.
use std::{
    fs::OpenOptions,
    io::{self, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use tauri::Manager;

const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug)]
pub enum Stage {
    Poll,
    Submit,
    Unbound,
    Recovered,
}

fn cause(reason: &str) -> &str {
    match reason {
        "network_error"
        | "read_timeout"
        | "read_timeout_account"
        | "read_timeout_quota"
        | "read_timeout_local"
        | "read_failed"
        | "rate_limited"
        | "service_unavailable"
        | "quota_unavailable"
        | "cli_unavailable"
        | "in_progress"
        | "desktop_unavailable"
        | "desktop_changed"
        | "desktop_index"
        | "workspace"
        | "identity_unavailable"
        | "changed"
        | "offline"
        | "login"
        | "storage_error"
        | "unknown"
        | "guard"
        | "quota"
        | "target"
        | "ready" => reason,
        _ => "other",
    }
}

fn append(dir: &Path, at: i64, stage: Stage, reason: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(dir.join("diagnostics.log"))?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 || meta.mode() & 0o077 != 0 {
        return Err(io::Error::other("unsafe diagnostics file"));
    }
    let line = format!("{at} {stage:?} {}\n", cause(reason));
    if meta.len() + line.len() as u64 > LIMIT {
        file.set_len(0)?;
    }
    file.write_all(line.as_bytes())
}

pub fn record(app: &tauri::AppHandle, stage: Stage, reason: &str) {
    if app.state::<crate::PanelCheck>().0 {
        return;
    }
    if let Ok(dir) = app.path().app_local_data_dir() {
        let _ = append(
            &dir.join("private"),
            crate::background::now(),
            stage,
            reason,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_private_log_drops_unknown_input_and_refuses_links() {
        let dir = std::env::temp_dir().join(format!("pacer-log-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("diagnostics.log");
        append(&dir, 100, Stage::Poll, "synthetic\nextra").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "100 Poll other\n");
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
        std::fs::write(&path, vec![0; LIMIT as usize]).unwrap();
        append(&dir, 101, Stage::Recovered, "ready").unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "101 Recovered ready\n"
        );
        std::fs::rename(&path, dir.join("original")).unwrap();
        std::os::unix::fs::symlink(dir.join("original"), &path).unwrap();
        assert!(append(&dir, 102, Stage::Submit, "unknown").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
