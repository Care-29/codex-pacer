//! Discover the Store package and verify its running GUI and bundled server.
//! Never launch a GUI or use a CLI from PATH.
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_TIMEOUT},
    System::Threading::{OpenProcess, WaitForSingleObject, CREATE_NO_WINDOW, PROCESS_SYNCHRONIZE},
};

type Result<T> = std::result::Result<T, &'static str>;
#[derive(Clone, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Host {
    pid: i32,
    server_pid: u32,
    cli: PathBuf,
}

static CACHE: Mutex<Option<(Instant, Option<Host>)>> = Mutex::new(None);

pub fn home() -> Result<PathBuf> {
    let dir = std::env::home_dir().ok_or("home")?.join(".codex");
    if std::env::var_os("CODEX_HOME").is_some_and(|p| Path::new(&p) != dir) {
        return Err("home");
    }
    Ok(dir)
}

fn alive(id: u32) -> bool {
    // Open only for synchronization. No write or termination rights.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
        if h.is_null() {
            return false;
        }
        let running = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        CloseHandle(h);
        running
    }
}

fn discover() -> Option<Host> {
    let ps = PathBuf::from(std::env::var_os("SystemRoot")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(ps)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../native/windows/discover.ps1"),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let end = Instant::now() + Duration::from_secs(12);
    while child.try_wait().ok()?.is_none() {
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    let h: Host = serde_json::from_slice(&output.stdout).ok()?;
    (h.pid > 0
        && h.cli.is_absolute()
        && h.cli.ends_with(r"resources\codex.exe")
        && alive(h.pid as u32)
        && alive(h.server_pid))
    .then_some(h)
}

// Avoid launching PowerShell for every visible panel tick. Re-enumerate before
// opening each stdio connection and again immediately before a durable claim.
fn current(force: bool) -> Option<Host> {
    let mut cache = CACHE.lock().ok()?;
    if !force {
        if let Some((when, entry)) = cache.as_ref() {
            if when.elapsed() < Duration::from_secs(if entry.is_some() { 30 } else { 5 }) {
                return checked_cache(&mut cache, alive);
            }
        }
    }
    let host = discover();
    *cache = Some((Instant::now(), host.clone()));
    host
}

// A dead GUI or bundled server must invalidate positive evidence immediately.
// Report the loss first. On the next check rediscover the complete process
// chain instead of staying offline for the rest of the 30-second cache TTL.
fn checked_cache(
    cache: &mut Option<(Instant, Option<Host>)>,
    running: impl Fn(u32) -> bool,
) -> Option<Host> {
    let host = cache.as_ref()?.1.as_ref()?;
    if running(host.pid as u32) && running(host.server_pid) {
        Some(host.clone())
    } else {
        *cache = None;
        None
    }
}

pub fn pid() -> i32 {
    current(false).map_or(0, |h| h.pid)
}

pub fn verify_instance(pid: i32) -> Result<PathBuf> {
    let old = current(false).ok_or("desktop_unavailable")?;
    if old.pid != pid || current(true).as_ref() != Some(&old) {
        return Err("desktop_changed");
    }
    Ok(old.cli)
}

pub fn server_command(pid: i32) -> Result<Command> {
    let mut cmd = Command::new(verify_instance(pid)?);
    cmd.creation_flags(CREATE_NO_WINDOW).current_dir(home()?);
    Ok(cmd)
}

pub fn same_directory(indexed: &str, reported: &str) -> bool {
    if indexed == reported {
        return !indexed.trim().is_empty();
    }
    let plain = indexed.strip_prefix(r"\\?\").unwrap_or(indexed);
    plain == reported.strip_prefix(r"\\?\").unwrap_or(reported)
        && matches!(
            plain.as_bytes(),
            [b'a'..=b'z' | b'A'..=b'Z', b':', b'\\', ..]
        )
        && Path::new(plain).is_dir()
        && same_file::is_same_file(indexed, reported).unwrap_or(false)
}

pub fn check_file(file: &std::fs::File) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
    {
        return Err(std::io::Error::other("unsafe workspace file"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dead_gui_or_server_forces_rediscovery_on_next_check() {
        let host = Host {
            pid: 10,
            server_pid: 20,
            cli: "fixture".into(),
        };
        for dead in [10, 20] {
            let mut cache = Some((Instant::now(), Some(host.clone())));
            assert!(checked_cache(&mut cache, |_| true).is_some());
            assert!(checked_cache(&mut cache, |id| id != dead).is_none());
            assert!(cache.is_none());
        }
        let mut negative = Some((Instant::now(), None));
        assert!(checked_cache(&mut negative, |_| panic!("no process")).is_none());
        assert!(negative.is_some());
    }

    #[test]
    fn only_existing_verbatim_drive_alias_matches() {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let name = dir.to_str().unwrap();
        let plain = name.strip_prefix(r"\\?\").unwrap();
        assert!(same_directory(name, plain));
        assert!(!same_directory(name, &format!(r"{}\other", plain)));
        assert!(!same_directory(r"\\?\UNC\server\share", r"\\server\share"));
        assert!(!same_directory("", ""));
    }
}
