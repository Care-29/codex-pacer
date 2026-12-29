//! Presence is not identity: the OS may have zero, one or multiple matching
//! processes. Only Standby / Unbound are reachable from this adapter.
use super::Core;
use std::sync::OnceLock;
use tauri::{Emitter, Manager};

static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
#[cfg(target_os = "macos")]
extern "C" {
    fn PacerStartDesktopObservation(changed: extern "C" fn(i32));
}
extern "C" fn changed(possible_desktop: i32) {
    if let Some(app) = APP.get() {
        // Retire the old worker under its own lock before clearing the last
        // rendered data/assertion. No old tick can re-publish after the clear.
        if let Some(service) = app.try_state::<crate::background::Service>() {
            if let Ok(mut h) = service.0.lock() {
                *h = crate::background::Host::default();
            }
        }
        if let Some(core) = app.try_state::<Core>() {
            if let Ok(mut r) = core.0.lock() {
                r.observe_desktop(possible_desktop != 0);
            }
        }
        if let Some(power) = app.try_state::<crate::power::Power>() {
            if let Ok(mut p) = power.0.lock() {
                p.update(false);
            }
        }
        crate::capsule::clear();
        #[cfg(windows)]
        crate::capsule::set_host_pid(possible_desktop.max(0));
        crate::power::signal().poke();
        // No runtime or user data in the event; UI requests a fresh snapshot.
        let _ = app.emit("pacer-presence-changed", ());
    }
}
pub(super) fn start(app: tauri::AppHandle) {
    if APP.set(app).is_ok() {
        // Called synchronously in Tauri's main-thread setup. Native callbacks
        // are main-queue only and remain valid for the life of this process.
        #[cfg(target_os = "macos")]
        unsafe {
            PacerStartDesktopObservation(changed)
        };
        #[cfg(windows)]
        std::thread::spawn(|| {
            let mut previous = -1;
            loop {
                let current = crate::usage::desktop_pid();
                if current != previous {
                    changed(current);
                    previous = current;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
    }
}
