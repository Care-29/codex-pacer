use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;
use tauri::{Emitter, Manager, State};
extern "C" {
    fn PacerHoldIdle() -> u32;
    fn PacerReleaseIdle(id: u32);
    fn PacerStartClock(f: extern "C" fn());
    fn PacerIdleEnabled(fixture: i32) -> i32;
    fn PacerSaveIdle(fixture: i32, on: i32);
    fn PacerConfirmQuit() -> i32;
    #[cfg(target_os = "macos")]
    fn PacerInstallQuit(f: extern "C" fn() -> i32);
}
#[derive(Default)]
pub struct Signal(Mutex<u64>, Condvar);
impl Signal {
    pub fn ticket(&self) -> u64 {
        *self.0.lock().unwrap()
    }
    pub fn poke(&self) {
        let mut v = self.0.lock().unwrap();
        *v = v.wrapping_add(1);
        self.1.notify_all()
    }
    pub fn wait(&self, t: u64) {
        let _unused =
            self.1
                .wait_timeout_while(self.0.lock().unwrap(), Duration::from_secs(1), |v| *v == t);
    }
}
static SIGNAL: OnceLock<Signal> = OnceLock::new();
pub fn signal() -> &'static Signal {
    SIGNAL.get_or_init(Signal::default)
}
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
extern "C" fn changed() {
    if let Some(a) = APP.get() {
        if let Some(c) = a.try_state::<super::Core>() {
            if let Ok(mut r) = c.0.lock() {
                r.request_quota_event();
            }
        }
        signal().poke();
        let _ = a.emit("pacer-clock-changed", ());
    }
}
#[cfg(target_os = "macos")]
extern "C" fn native_quit() -> i32 {
    let Some(a) = APP.get() else { return 1 };
    let pending = a
        .try_state::<super::Core>()
        .and_then(|c| c.0.lock().ok()?.has_unfinished().ok())
        .unwrap_or(true);
    (!pending || confirm_quit()).into()
}
pub fn observe(a: tauri::AppHandle) {
    if APP.set(a).is_ok() {
        unsafe {
            PacerStartClock(changed);
            #[cfg(target_os = "macos")]
            PacerInstallQuit(native_quit);
        }
    }
}
pub fn confirm_quit() -> bool {
    unsafe { PacerConfirmQuit() != 0 }
}
pub struct Idle {
    id: u32,
    enabled: bool,
    persist: bool,
    fixture: bool,
    failed: bool,
}
impl Idle {
    pub fn new(fixture: bool, persist: bool) -> Self {
        Self {
            id: 0,
            enabled: !persist || unsafe { PacerIdleEnabled(fixture.into()) != 0 },
            persist,
            fixture,
            failed: false,
        }
    }
    pub fn update(&mut self, work: bool) {
        if !self.enabled || !work {
            if self.id != 0 {
                unsafe { PacerReleaseIdle(self.id) };
                self.id = 0;
            }
            self.failed = false;
        } else if self.id == 0 {
            self.id = unsafe { PacerHoldIdle() };
            self.failed = self.id == 0;
        }
    }
}
impl Drop for Idle {
    fn drop(&mut self) {
        self.update(false)
    }
}
pub struct Power(pub Mutex<Idle>);
#[derive(serde::Serialize)]
pub struct Status {
    enabled: bool,
    held: bool,
    unavailable: bool,
}
#[tauri::command]
pub fn idle_status(power: State<'_, Power>) -> Result<Status, &'static str> {
    let p = power.0.lock().map_err(|_| "unavailable")?;
    Ok(Status {
        enabled: p.enabled,
        held: p.id != 0,
        unavailable: p.failed,
    })
}
#[tauri::command]
pub fn set_idle(power: State<'_, Power>, enabled: bool) -> Result<(), &'static str> {
    let mut p = power.0.lock().map_err(|_| "unavailable")?;
    p.enabled = enabled;
    if !enabled {
        p.update(false)
    }
    if p.persist {
        unsafe { PacerSaveIdle(p.fixture.into(), enabled.into()) }
    }
    signal().poke();
    Ok(())
}
pub fn automatic(s: &str) -> bool {
    matches!(
        s,
        "NotDue"
            | "Ready"
            | "WaitForIdle"
            | "WaitQuota"
            | "WaitGuard"
            | "WaitForEarlier"
            | "RefreshReset"
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_automatic_states_hold() {
        for s in [
            "NotDue",
            "WaitForIdle",
            "WaitQuota",
            "WaitGuard",
            "RefreshReset",
        ] {
            assert!(automatic(s));
        }
        for s in [
            "Unknown",
            "Failed",
            "Reconcile",
            "ConfirmMissed",
            "TargetUnverified",
            "WaitEnvironment",
            "Delivered",
            "Paused",
            "ConfirmReset",
        ] {
            assert!(!automatic(s))
        }
    }
    #[test]
    fn signal_before_wait_is_not_lost() {
        let s = Signal::default();
        let t = s.ticket();
        s.poke();
        let start = std::time::Instant::now();
        s.wait(t);
        assert!(start.elapsed() < Duration::from_millis(300));
    }
}
