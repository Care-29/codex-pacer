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
    stale: i32,
}
extern "C" {
    fn PacerStartCapsule(
        window: *mut std::ffi::c_void,
        f: i32,
        p: i32,
        test: i32,
        action: extern "C" fn(i32),
    );
    fn PacerShowGauge(g: Gauge);
    fn PacerCapsulePrefs() -> i32;
    fn PacerCapsuleSet(v: i32);
    fn PacerCapsuleTheme() -> i32;
    fn PacerCapsuleSetTheme(v: i32);
    fn PacerCapsuleLang() -> i32;
    fn PacerCapsuleSetLang(v: i32);
    #[cfg(target_os = "macos")]
    fn PacerPresentMain();
    #[cfg(target_os = "macos")]
    fn PacerCollapse();
    #[cfg(windows)]
    fn PacerCanHide() -> i32;
    #[cfg(windows)]
    fn PacerSetHostPid(pid: i32);
    #[cfg(windows)]
    fn PacerPreparePresent();
    #[cfg(windows)]
    fn PacerBeginCollapse() -> i32;
    #[cfg(windows)]
    fn PacerAfterCollapse();
    #[cfg(windows)]
    fn PacerSyncOrder();
    fn PacerCheckClickAdd() -> i32;
    fn PacerGaugeTest() -> i32;
    fn PacerSetEditing(editing: i32);
    fn PacerAddEnabled() -> i32;
}
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();
// Only a navigation intent. No target or prompt crosses a session boundary.
// Multiple clicks before the WebView is ready open a single editor.
static PENDING: AtomicI32 = AtomicI32::new(0);
#[tauri::command]
pub fn take_panel_action() -> i32 {
    PENDING.swap(0, Ordering::AcqRel)
}

pub fn present(app: &tauri::AppHandle) {
    // Go through Tao so its visibility flags stay in sync with the HWND.
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        // Guard notices can originate on the background worker. The Win32
        // dropdown state and both window handles belong to the UI thread.
        let _ = app.run_on_main_thread(move || {
            unsafe { PacerPreparePresent() };
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
            unsafe { PacerSyncOrder() };
        });
    }
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(|| unsafe { PacerPresentMain() });
}
fn hide_now(app: &tauri::AppHandle) {
    #[cfg(windows)]
    if let Some(window) = app.get_webview_window("main") {
        if unsafe { PacerCanHide() } != 0 {
            let _ = window.hide();
        } else {
            let _ = window.minimize();
        }
        unsafe { PacerAfterCollapse() };
    }
}
pub fn collapse(app: &tauri::AppHandle) {
    #[cfg(windows)]
    if app.get_webview_window("main").is_some() {
        if unsafe { PacerBeginCollapse() } != 0 {
            return;
        }
        hide_now(app);
    }
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(|| unsafe { PacerCollapse() });
}
extern "C" fn open(action: i32) {
    if let Some(a) = APP.get() {
        if action == 9 {
            let _ = a.emit("pacer-capsule-changed", ());
            return;
        }
        if action == 8 {
            hide_now(a);
            return;
        }
        if action == 7 {
            collapse(a);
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
                collapse(a);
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
            present(a);
            // A click can originate in an inactive capsule. Request keyboard
            // focus once the WebView is visible, before the editor focuses its field.
            if matches!(action, 1 | 5) && !w.is_focused().unwrap_or(false) {
                let _ = w.set_focus();
            }
            let _ = w.emit("pacer-panel-action", ());
        }
    }
}
pub fn start(app: tauri::AppHandle, demo: bool, persist: bool, test: bool) {
    let window = app.get_webview_window("main").expect("main window");
    #[cfg(windows)]
    let native = window.hwnd().expect("Windows handle").0;
    #[cfg(target_os = "macos")]
    let native = window.ns_window().expect("macOS window");
    if APP.set(app).is_ok() {
        unsafe { PacerStartCapsule(native, demo.into(), persist.into(), test.into(), open) }
        #[cfg(windows)]
        if !test {
            present(window.app_handle());
        }
    }
}
#[cfg(windows)]
pub fn set_host_pid(pid: i32) {
    unsafe { PacerSetHostPid(pid.max(0)) };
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
        stale: 0,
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
    if !(0..=254).contains(&value) || value & 3 == 3 {
        return Err("invalid_input");
    }
    unsafe { PacerCapsuleSet(value) };
    Ok(())
}
fn theme_name(id: i32) -> &'static str {
    match id {
        1 => "paper-bot",
        2 => "sage-cat",
        3 => "retro-duck",
        4 => "terminal-kaomoji",
        5 => "cobalt-ghost",
        _ => "pixel-monster",
    }
}
fn theme_id(name: &str) -> Option<i32> {
    match name {
        "pixel-monster" => Some(0),
        "paper-bot" => Some(1),
        "sage-cat" => Some(2),
        "retro-duck" => Some(3),
        "terminal-kaomoji" => Some(4),
        "cobalt-ghost" => Some(5),
        _ => None,
    }
}
#[tauri::command]
pub fn capsule_theme() -> String {
    theme_name(unsafe { PacerCapsuleTheme() }).to_string()
}
#[tauri::command]
pub fn set_capsule_theme(theme: String) -> Result<(), &'static str> {
    let id = theme_id(&theme).ok_or("invalid_theme")?;
    unsafe { PacerCapsuleSetTheme(id) };
    Ok(())
}
#[tauri::command]
pub fn capsule_locale() -> String {
    if unsafe { PacerCapsuleLang() } == 1 {
        "en".to_string()
    } else {
        "zh".to_string()
    }
}
#[tauri::command]
pub fn set_capsule_locale(locale: String) -> Result<(), &'static str> {
    let id = match locale.as_str() {
        "zh" => 0,
        "en" => 1,
        _ => return Err("invalid_locale"),
    };
    unsafe { PacerCapsuleSetLang(id) };
    Ok(())
}
#[tauri::command]
pub fn capsule_smoke(s: tauri::State<'_, Smoke>) -> bool {
    s.0 && unsafe { PacerGaugeTest() != 0 }
}

pub fn stale(q: codex_pacer_core::quota::Diagnostic) {
    let g = Gauge {
        ready: 1,
        stale: 1,
        five: q.five,
        week: q.week,
        updated: q.at,
        ..Gauge::default()
    };
    unsafe { PacerShowGauge(g) }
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
        stale: 0,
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
pub fn set_panel_editing(editing: bool) {
    unsafe { PacerSetEditing(editing.into()) }
}
#[tauri::command]
pub fn panel_add_enabled() -> bool {
    unsafe { PacerAddEnabled() != 0 }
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

#[tauri::command]
pub fn panel_check_hidden(
    window: tauri::WebviewWindow,
    check: tauri::State<super::PanelCheck>,
) -> bool {
    check.0 && matches!(window.is_visible(), Ok(false))
}
