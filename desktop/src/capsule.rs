use super::{background::Host, Smoke};
use codex_pacer_core::{fixture::Report, plans::Plan};
use std::sync::{
    atomic::{AtomicI32, Ordering},
    OnceLock,
};
use tauri::{Emitter, Manager};
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Gauge {
    ready: i32,
    wait: i32,
    attention: i32,
    guard: i32,
    five: f64,
    week: f64,
    updated: i64,
    freset: i64,
    wreset: i64,
    next: i64,
}
extern "C" {
    fn PacerStartCapsule(f: i32, p: i32, test: i32, action: extern "C" fn(i32));
    fn PacerShowGauge(g: Gauge);
    fn PacerCapsulePrefs() -> i32;
    fn PacerCapsuleSet(v: i32);
    fn PacerPresentMain(window: *mut std::ffi::c_void);
    fn PacerCheckClickAdd() -> i32;
    fn PacerGaugeTest() -> i32;
}
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
// Only a navigation intent. No target or prompt crosses a session boundary.
// Multiple clicks before the WebView is ready open a single editor.
static PENDING: AtomicI32 = AtomicI32::new(0);
#[tauri::command]
pub fn take_panel_action() -> i32 {
    PENDING.swap(0, Ordering::AcqRel)
}

pub fn present(w: &tauri::WebviewWindow) {
    if let Ok(ptr) = w.ns_window() {
        // Called on the main thread by AppKit actions or the reopen callback.
        unsafe { PacerPresentMain(ptr) };
    } else {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
extern "C" fn open(action: i32) {
    if let Some(a) = APP.get() {
        if action == 9 {
            let _ = a.emit("pacer-capsule-changed", ());
            return;
        }
        if action == 6 {
            let strong = a
                .try_state::<super::background::Service>()
                .and_then(|h| {
                    h.0.lock()
                        .ok()?
                        .latest
                        .as_ref()
                        .map(|r| r.guard.stopped || r.guard.deadline.is_some())
                })
                .unwrap_or(false);
            if !strong {
                if let Some(w) = a.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            return;
        }
        if action == 4 {
            a.exit(0);
            return;
        }
        if let Some(w) = a.get_webview_window("main") {
            if matches!(action, 1 | 2 | 5) {
                PENDING.store(action, Ordering::Release);
            }
            present(&w);
            let _ = w.emit("pacer-panel-action", ());
        }
    }
}
pub fn start(app: tauri::AppHandle, demo: bool, persist: bool, test: bool) {
    if APP.set(app).is_ok() {
        unsafe { PacerStartCapsule(demo.into(), persist.into(), test.into(), open) }
    }
}
pub fn clear() {
    PENDING.store(0, Ordering::Release);
    unsafe {
        PacerShowGauge(Gauge::default());
    }
}
pub fn report(_h: &Host, r: &Report, plans: &[Plan]) {
    let valid = r.quota.usable;
    let manual = |s: &str| {
        matches!(
            s,
            "Unknown"
                | "Failed"
                | "ConfirmMissed"
                | "ConfirmReset"
                | "TargetUnverified"
                | "QuotaReview"
        )
    };
    let g = Gauge {
        ready: 1,
        wait: plans.len().min(i32::MAX as usize) as i32,
        attention: r.rows.iter().any(|x| manual(&x.state)).into(),
        guard: r.guard.pause_new.into(),
        five: r.quota.five.unwrap_or(-1.),
        week: r.quota.week.unwrap_or(-1.),
        updated: r.quota.sampled_at.unwrap_or(0),
        freset: if valid { r.five_reset } else { 0 },
        wreset: if valid { r.week_reset } else { 0 },
        next: plans
            .iter()
            .filter(|p| {
                !p.paused
                    && r.rows
                        .iter()
                        .any(|row| row.id == p.id && super::power::automatic(&row.state))
            })
            .map(|p| p.due)
            .min()
            .unwrap_or(0),
    };
    unsafe { PacerShowGauge(g) }
}
// Tauri's sync commands execute on the calling UI thread on desktop.
#[tauri::command]
pub fn capsule_prefs() -> i32 {
    unsafe { PacerCapsulePrefs() }
}
#[tauri::command]
pub fn set_capsule_prefs(value: i32) -> Result<(), &'static str> {
    if !(0..=126).contains(&value) || value & 3 == 3 {
        return Err("invalid_input");
    }
    unsafe { PacerCapsuleSet(value) };
    Ok(())
}
#[tauri::command]
pub fn capsule_smoke(s: tauri::State<'_, Smoke>) -> bool {
    s.0 && unsafe { PacerGaugeTest() != 0 }
}

pub fn live(
    q: codex_pacer_core::quota::Diagnostic,
    count: usize,
    attention: bool,
    blocked: bool,
    next: Option<i64>,
) {
    let g = Gauge {
        ready: 1,
        wait: count.min(i32::MAX as usize) as i32,
        attention: attention.into(),
        guard: blocked.into(),
        five: q.five,
        week: q.week,
        updated: q.at,
        freset: q.five_reset,
        wreset: q.week_reset,
        next: next.unwrap_or(0),
    };
    unsafe { PacerShowGauge(g) }
}

#[tauri::command]
pub fn panel_press_add(
    app: tauri::AppHandle,
    check: tauri::State<super::PanelCheck>,
) -> Result<(), &'static str> {
    if !check.0 {
        return Err("not_in_check");
    }
    app.run_on_main_thread(|| {
        if unsafe { PacerCheckClickAdd() } == 0 {
            eprintln!("native add failed hit test");
        }
    })
    .map_err(|_| "native_button")
}
#[tauri::command]
pub fn panel_is_front(
    window: tauri::WebviewWindow,
    check: tauri::State<super::PanelCheck>,
) -> bool {
    check.0
        && window.is_visible().unwrap_or(false)
        && !window.is_minimized().unwrap_or(true)
        && window.is_focused().unwrap_or(false)
}

#[tauri::command]
pub fn panel_check_minimize(
    window: tauri::WebviewWindow,
    hide: bool,
    check: tauri::State<super::PanelCheck>,
) -> Result<(), &'static str> {
    if !check.0 {
        return Err("not_in_check");
    }
    if hide {
        window.hide()
    } else {
        window.minimize()
    }
    .map_err(|_| "minimize")
}
#[tauri::command]
pub fn panel_check_minimized(
    window: tauri::WebviewWindow,
    check: tauri::State<super::PanelCheck>,
) -> bool {
    check.0 && window.is_minimized().unwrap_or(false)
}
