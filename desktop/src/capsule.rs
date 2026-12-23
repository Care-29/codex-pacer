use super::{background::Host, Smoke};
use codex_pacer_core::{fixture::Report, plans::Plan};
use std::sync::OnceLock;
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
    fn PacerGaugeTest() -> i32;
}
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
extern "C" fn open(action: i32) {
    if let Some(a) = APP.get() {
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
            let _ = w.show();
            let _ = w.set_focus();
            let _ = w.emit("pacer-panel-action", action);
        }
    }
}
pub fn start(app: tauri::AppHandle, demo: bool, persist: bool, test: bool) {
    if APP.set(app).is_ok() {
        unsafe { PacerStartCapsule(demo.into(), persist.into(), test.into(), open) }
    }
}
pub fn clear() {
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
