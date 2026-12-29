use super::{code, Core};
use codex_pacer_core::{
    fixture::{Inputs, Report},
    Epoch,
};
use std::sync::Mutex;
use tauri::{Manager, State};

#[derive(Default)]
pub struct Host {
    pub epoch: Option<Epoch>,
    pub config: Inputs,
    pub latest: Option<Report>,
    pub error: bool,
    pub notice: Option<String>,
    pub last_block: Option<String>,
    pub deferred: Vec<codex_pacer_core::guard::Key>,
}
impl Host {
    pub fn bind(&mut self, e: Epoch, c: Inputs) {
        *self = Self {
            epoch: Some(e),
            config: c,
            ..Default::default()
        };
    }
    pub fn check(&self, e: &Epoch) -> Result<(), &'static str> {
        if self.epoch.as_ref() == Some(e) {
            Ok(())
        } else {
            Err("stale_binding")
        }
    }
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
        #[cfg(windows)]
        if libc::localtime_s(tm.as_mut_ptr(), &n) != 0 {
            return None;
        }
        #[cfg(unix)]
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
            let ticket = crate::power::signal().ticket();
            let mut route = None;
            {
                let host = app.state::<Service>();
                let core = app.state::<Core>();
                // All operations taking both locks use host -> core. No bridge I/O.
                let Ok(mut h) = host.0.lock() else { break };
                if h.check(&epoch).is_err() {
                    break;
                }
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
                        if let Ok(mut p) = app.state::<crate::power::Power>().0.lock() {
                            p.update(
                                h.config.online
                                    && !report.quota.needs_manual
                                    && report
                                        .rows
                                        .iter()
                                        .any(|x| crate::power::automatic(&x.state)),
                            );
                        }
                        if let Ok(plans) = r.plans(&epoch) {
                            crate::capsule::report(&h, &report, &plans);
                        } else {
                            crate::capsule::clear();
                        }
                        if report.affected_targets > 0 {
                            let mut windows = vec![];
                            for k in &report.guard.blocking_keys {
                                let w = if k.window == codex_pacer_core::scheduler::Window::Week {
                                    "周额度"
                                } else {
                                    "5 小时额度"
                                };
                                if !windows.contains(&w) {
                                    windows.push(w);
                                }
                            }
                            h.last_block = Some(format!(
                                "{}保护限制了 {} 个待发目标",
                                windows.join("、"),
                                report.affected_targets
                            ));
                        } else if report
                            .rows
                            .iter()
                            .any(|r| r.state == "WaitQuota" || r.state == "QuotaReview")
                        {
                            h.last_block = Some(
                                if report.guard.stale {
                                    "额度数据失效"
                                } else if report.guard.exhausted {
                                    "额度耗尽"
                                } else {
                                    "任务等待人工恢复"
                                }
                                .into(),
                            );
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
                        if let Ok(mut p) = app.state::<crate::power::Power>().0.lock() {
                            p.update(false);
                        }
                        crate::capsule::clear();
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
            crate::power::signal().wait(ticket);
        }
        // A newer binding owns its own assertion. The retiring worker must
        // never release resources a replacement worker has already acquired.
        if let Ok(h) = app.state::<Service>().0.lock() {
            if h.epoch.is_none() || h.epoch.as_ref() == Some(&epoch) {
                if let Ok(mut p) = app.state::<crate::power::Power>().0.lock() {
                    p.update(false);
                }
            }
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
        .require_fixture(&epoch)
        .map_err(code)?;
    h.check(&epoch)?;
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
    quota_review: Option<bool>,
    reviewed_reset: Option<i64>,
) -> Result<(), &'static str> {
    let h = host.0.lock().map_err(|_| "unavailable")?;
    h.check(&epoch)?;
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    let n = now();
    r.poll_fixture_quota(&epoch, n, &h.config, codex_pacer_core::quota::Reason::Timer)
        .map_err(code)?;
    let sample = r.fresh_quota(&epoch, n).map_err(code)?;
    use codex_pacer_core::taskdesk::When;
    if matches!(editor.when, When::Five | When::Week) {
        let actual = sample.map(|s| {
            if matches!(editor.when, When::Five) {
                s.five.reset
            } else {
                s.week.reset
            }
        });
        if reviewed_reset.is_none() || reviewed_reset != actual {
            return Err("reset_changed_review_again");
        }
    }
    let fresh = sample.is_some();
    r.save_fixture_policy(&epoch, editor, n, fresh, quota_review)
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

#[cfg(test)]
mod cache_tests {
    use super::*;
    use codex_pacer_core::{Runtime, Store};
    use tauri::test::{mock_builder, mock_context, noop_assets};
    #[test]
    fn cached_report_is_hidden_after_account_or_instance_changes() {
        let mut r = Runtime::new(Store::memory().unwrap());
        let p = r.observe_desktop(true);
        let a = r.confirm_identity(&p, "fixture-only").unwrap();
        r.finish_sync(&a).unwrap();
        let mut h = Host::default();
        h.bind(a.clone(), Inputs::default());
        h.latest = Some(r.fixture_tick(&a, 10, 3, &h.config).unwrap());
        let app = mock_builder()
            .manage(Core(Mutex::new(r)))
            .manage(Service(Mutex::new(h)))
            .build(mock_context(noop_assets()))
            .unwrap();
        assert!(fixture_report(app.state(), app.state(), a.clone())
            .unwrap()
            .is_some());
        let bind = |k: &str| {
            let c = app.state::<Core>();
            let mut r = c.0.lock().unwrap();
            let p = r.observe_desktop(true);
            let e = r.confirm_identity(&p, k).unwrap();
            r.finish_sync(&e).unwrap();
            e
        };
        let b = bind("another-synthetic-account");
        assert!(fixture_report(app.state(), app.state(), b).is_err());
        let newer = bind("fixture-only");
        assert!(fixture_report(app.state(), app.state(), newer).is_err());
    }
}
