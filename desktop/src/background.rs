use super::{code, Core};
use codex_pacer_core::{
    fixture::{Inputs, Report},
    Epoch,
};
use std::sync::Mutex;
use tauri::{Manager, State};

#[derive(Default)]
pub struct Host {
    pub config: Inputs,
    pub latest: Option<Report>,
    pub error: bool,
    pub notice: Option<String>,
    pub deferred: Vec<codex_pacer_core::guard::Key>,
}
pub struct Service(pub Mutex<Host>);
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(-1)
}
pub fn minute(n: i64) -> Option<usize> {
    let mut tm = std::mem::MaybeUninit::<libc::tm>::uninit();
    // localtime_r fills our caller-owned storage. Monday 00:00 is zero.
    let tm = unsafe {
        if libc::localtime_r(&n, tm.as_mut_ptr()).is_null() {
            return None;
        }
        tm.assume_init()
    };
    Some((((tm.tm_wday + 6) % 7) * 1440 + tm.tm_hour * 60 + tm.tm_min) as usize)
}
pub fn start(app: tauri::AppHandle, epoch: Epoch, bg_smoke: bool) {
    std::thread::spawn(move || {
        loop {
            let mut route = None;
            {
                let host = app.state::<Service>();
                let core = app.state::<Core>();
                // All operations taking both locks use host -> core. No bridge I/O.
                let Ok(mut h) = host.0.lock() else { break };
                let Ok(mut r) = core.0.lock() else { break };
                let n = now();
                let result = minute(n)
                    .ok_or(codex_pacer_core::Error::Invalid)
                    .and_then(|m| r.fixture_tick(&epoch, n, m, &h.config));
                match result {
                    Ok(report) => {
                        let done =
                            bg_smoke && report.delivered.iter().any(|id| id == "background-smoke");
                        let mut keys = std::mem::take(&mut h.deferred);
                        keys.extend(report.guard.notify.iter().copied());
                        if !keys.is_empty() {
                            if let Ok((_, rules)) = r.guard_rules(&epoch) {
                                route = crate::guarddesk::prepare(&keys, &rules, &mut h.notice);
                            }
                        }
                        h.error = false;
                        h.latest = Some(report);
                        if done {
                            println!("background smoke: window close observed; headless simulated delivery OK");
                            app.exit(0);
                            break;
                        }
                    }
                    Err(_) => {
                        h.latest = None;
                        h.error = true
                    }
                }
            }
            if !bg_smoke && !app.state::<crate::Smoke>().0 {
                if let Some(route) = route {
                    crate::guarddesk::deliver(&app, route);
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}
#[tauri::command]
pub fn fixture_report(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
) -> Result<Option<Report>, &'static str> {
    let h = host.0.lock().map_err(|_| "unavailable")?;
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .plans(&epoch)
        .map_err(code)?;
    if h.error {
        return Err("fixture_error");
    }
    Ok(h.latest.clone())
}

#[tauri::command]
pub fn save_editor(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
    editor: codex_pacer_core::taskdesk::Editor,
) -> Result<(), &'static str> {
    let h = host.0.lock().map_err(|_| "unavailable")?;
    let fresh = h.config.fresh && h.config.online;
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .save_fixture_task(&epoch, editor, now(), fresh)
        .map_err(code)
}
#[tauri::command]
pub fn task_action(
    core: State<'_, Core>,
    epoch: Epoch,
    id: String,
    version: i64,
    action: codex_pacer_core::taskdesk::Action,
) -> Result<(), &'static str> {
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .fixture_action(&epoch, &id, version, action, now())
        .map_err(code)
}
