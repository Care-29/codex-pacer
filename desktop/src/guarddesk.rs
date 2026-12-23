use crate::{
    background::{minute, now, Service},
    code, Core, Smoke,
};
use codex_pacer_core::{
    fixture::Inputs,
    guard::{Action, Key, Response, Rule},
    Epoch,
};
use std::sync::atomic::{AtomicI32, Ordering};
use tauri::{Manager, State};
static PERMISSION: AtomicI32 = AtomicI32::new(0);
extern "C" {
    fn PacerNotificationAccess(request: i32, cb: extern "C" fn(i32));
    fn PacerPostGuardNotice(cb: extern "C" fn(i32));
}
extern "C" fn status(v: i32) {
    PERMISSION.store(v, Ordering::Relaxed);
}
pub fn check_access() {
    unsafe { PacerNotificationAccess(0, status) }
}
#[derive(serde::Serialize)]
pub struct Settings {
    version: i64,
    rules: Vec<Rule>,
    inputs: Inputs,
    permission: i32,
    notice: Option<String>,
    last_block: Option<String>,
    native: codex_pacer_core::native_work::View,
}
#[tauri::command]
pub fn fixture_settings(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
) -> Result<Settings, &'static str> {
    let h = host.0.lock().map_err(|_| "unavailable")?;
    h.check(&epoch)?;
    let r = core.0.lock().map_err(|_| "unavailable")?;
    r.require_fixture(&epoch).map_err(code)?;
    let (version, rules) = r.guard_rules(&epoch).map_err(code)?;
    Ok(Settings {
        version,
        rules,
        inputs: h.config.clone(),
        permission: PERMISSION.load(Ordering::Relaxed),
        notice: h.notice.clone(),
        last_block: h.last_block.clone(),
        native: r.native_view(&epoch).map_err(code)?,
    })
}
#[tauri::command]
pub fn inspect_rules(
    core: State<'_, Core>,
    epoch: Epoch,
    rules: Vec<Rule>,
) -> Result<Option<codex_pacer_core::guard::Overlap>, &'static str> {
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .require_fixture(&epoch)
        .map_err(code)?;
    codex_pacer_core::guard::Policy::overlap(&rules).map_err(code)
}
#[tauri::command]
pub fn fixture_set_rules(
    core: State<'_, Core>,
    epoch: Epoch,
    version: i64,
    rules: Vec<Rule>,
) -> Result<i64, &'static str> {
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    r.require_fixture(&epoch).map_err(code)?;
    r.set_guard_rules(&epoch, version, rules)
        .map_err(|e| match e {
            codex_pacer_core::Error::Conflict => "overlap_or_changed",
            _ => code(e),
        })
}
#[tauri::command]
pub fn fixture_set_inputs(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
    inputs: Inputs,
) -> Result<(), &'static str> {
    let mut h = host.0.lock().map_err(|_| "unavailable")?;
    h.check(&epoch)?;
    let r = core.0.lock().map_err(|_| "unavailable")?;
    r.save_fixture_config(&epoch, &inputs).map_err(code)?;
    h.config = inputs;
    crate::power::signal().poke();
    Ok(())
}
#[derive(serde::Deserialize)]
pub enum Choice {
    Allow,
    Snooze,
    Window,
    Stop,
}
#[tauri::command]
pub fn fixture_guard_reply(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
    version: i64,
    key: Key,
    choice: Choice,
) -> Result<(), &'static str> {
    let mut h = host.0.lock().map_err(|_| "unavailable")?;
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    r.require_fixture(&epoch).map_err(code)?;
    let n = now();
    h.check(&epoch)?;
    r.poll_fixture_quota(&epoch, n, &h.config, codex_pacer_core::quota::Reason::Timer)
        .map_err(code)?;
    let obs = r
        .quota_observation(
            &epoch,
            n,
            minute(n).ok_or("invalid_clock")?,
            !h.config.idle || r.fixture_has_request(&epoch, n).map_err(code)?,
            h.config.countdown,
        )
        .map_err(code)?;
    let reply = match choice {
        Choice::Allow => Response::Allow,
        Choice::Window => Response::AllowWindow,
        Choice::Snooze => Response::SnoozeUntil(n + 900),
        Choice::Stop => {
            let (_, rules) = r.guard_rules(&epoch).map_err(code)?;
            if action(&rules, &key).is_none_or(|a| a < Action::Countdown) {
                return Err("invalid_input");
            }
            Response::StopNow
        }
    };
    let outcome = r
        .guard_check(&epoch, obs, Some((version, key, reply)))
        .map_err(code)?;
    h.deferred.extend(outcome.notify.iter().cloned());
    if let Some(t) = h.latest.as_mut() {
        t.guard = outcome
    }
    Ok(())
}
#[tauri::command]
pub fn fixture_enable_notifications(
    core: State<'_, Core>,
    smoke: State<'_, Smoke>,
    epoch: Epoch,
) -> Result<(), &'static str> {
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .require_fixture(&epoch)
        .map_err(code)?;
    if smoke.0 {
        status(2)
    } else {
        unsafe { PacerNotificationAccess(1, status) }
    }
    Ok(())
}
#[tauri::command]
pub fn refresh_quota(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
) -> Result<(), &'static str> {
    let h = host.0.lock().map_err(|_| "unavailable")?;
    h.check(&epoch)?;
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    let n = now();
    r.poll_fixture_quota(
        &epoch,
        n,
        &h.config,
        codex_pacer_core::quota::Reason::Manual,
    )
    .map_err(code)?;
    crate::power::signal().poke();
    if r.fresh_quota(&epoch, n).map_err(code)?.is_none() {
        return Err("quota_unavailable");
    }
    Ok(())
}
#[tauri::command]
pub fn quota_recovery(
    core: State<'_, Core>,
    epoch: Epoch,
    manual: bool,
) -> Result<(), &'static str> {
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    r.set_quota_recovery(&epoch, manual).map_err(code)?;
    crate::power::signal().poke();
    Ok(())
}
fn action(r: &[Rule], k: &Key) -> Option<Action> {
    r.iter()
        .find(|r| r.revision == k.rule)?
        .levels
        .iter()
        .find(|l| l.window == k.window && l.id == k.threshold)
        .map(|l| l.action)
}
#[derive(Debug, PartialEq)]
pub enum Route {
    System,
    Panel,
}
fn route(a: Action, perm: i32) -> Route {
    if a == Action::Notify && perm == 1 {
        Route::System
    } else {
        Route::Panel
    }
}
pub fn prepare(keys: &[Key], rules: &[Rule], notice: &mut Option<String>) -> Option<Route> {
    let strongest = keys.iter().filter_map(|k| action(rules, k)).max()?;
    let dest = route(strongest, PERMISSION.load(Ordering::Relaxed));
    *notice = Some(
        if dest == Route::Panel {
            "保护规则已触发，请在面板查看。"
        } else {
            "已请求系统提醒，也可在面板查看。"
        }
        .into(),
    );
    Some(dest)
}
static NOTIFY_APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();
extern "C" fn post_failed(v: i32) {
    status(v);
    if let Some(app) = NOTIFY_APP.get() {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
        }
    }
}
pub fn deliver(app: &tauri::AppHandle, dest: Route) {
    match dest {
        Route::System => {
            let _ = NOTIFY_APP.set(app.clone());
            unsafe { PacerPostGuardNotice(post_failed) }
        }
        Route::Panel => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denied_unrequested_and_unavailable_preserve_panel_fallback() {
        for v in [0, 2, 3] {
            assert_eq!(route(Action::Notify, v), Route::Panel)
        }
        assert_eq!(route(Action::Notify, 1), Route::System);
        assert_eq!(route(Action::Countdown, 1), Route::Panel);
    }
}
