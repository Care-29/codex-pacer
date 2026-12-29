#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]

use codex_pacer_core::{Epoch, Error, Runtime, Snapshot, Store};
use std::sync::Mutex;
use tauri::{Manager, State};

mod background;
mod bridge;
mod capsule;
mod diagnostics;
mod live;
mod power;
mod usage;
#[cfg(windows)]
mod windows;
use capsule::{
    capsule_locale, capsule_prefs, capsule_smoke, capsule_theme, set_capsule_locale,
    set_capsule_prefs, set_capsule_theme,
};
use power::{idle_status, set_idle};
mod guarddesk;
mod native_work;
use native_work::{acknowledge_native, set_native_pref, simulate_native_started};
mod saved_lock;
use guarddesk::{
    fixture_enable_notifications, fixture_guard_reply, fixture_set_inputs, fixture_set_rules,
    fixture_settings, inspect_rules, quota_recovery, refresh_quota,
};
mod lifecycle;
use background::{fixture_report, save_editor, task_action};

struct Core(Mutex<Runtime>);
struct Demo(bool);
struct Smoke(bool);
struct PanelCheck(bool);
#[tauri::command]
fn panel_check(state: State<PanelCheck>) -> bool {
    state.0
}
#[tauri::command]
fn finish_panel_check(
    app: tauri::AppHandle,
    state: State<PanelCheck>,
    ok: bool,
    stage: Option<String>,
) {
    if state.0 && !ok {
        eprintln!(
            "Failed at {}",
            match stage.as_deref() {
                Some("early_add") => "add before mount",
                Some("panel_first_focus") => "bring to front after scheduling checks",
                Some("panel_after_hide") => "restore after hiding",
                Some("panel_after_minimize") => "restore after minimizing",
                Some("first_consent") => "first-use acknowledgement",
                Some("duplicate_save") => "duplicate submission",
                Some("lost_draft") => "draft recovery",
                Some("repeated_consent") => "repeated acknowledgement",
                Some("panel_check_minimized") => "minimize",
                Some(other) => other,
                None => "editor",
            }
        )
    }
    if state.0 {
        println!(
            "Ordinary panel, bilingual stale quota, retry, identity loss, recovery, focus, target, consent and scheduling = {ok}"
        );
        app.exit(if ok { 0 } else { 2 })
    }
}
#[tauri::command]
fn smoke_enabled(smoke: State<'_, Smoke>) -> bool {
    smoke.0
}
#[tauri::command]
async fn smoke_nap(smoke: State<'_, Smoke>) -> Result<(), &'static str> {
    if !smoke.0 {
        return Err("not_in_smoke_mode");
    }
    tauri::async_runtime::spawn_blocking(|| {
        std::thread::sleep(std::time::Duration::from_millis(100))
    })
    .await
    .map_err(|_| "smoke_timer")
}
#[tauri::command]
fn smoke_mark(smoke: State<'_, Smoke>, stage: u8) {
    if smoke.0 {
        eprintln!("fixture UI checkpoint {stage}");
    }
}
#[tauri::command]
fn finish_smoke(
    app: tauri::AppHandle,
    smoke: State<'_, Smoke>,
    ok: bool,
    stage: Option<String>,
) -> Result<(), &'static str> {
    if !smoke.0 {
        return Err("not_in_smoke_mode");
    }
    if ok {
        println!(
            "pacer ui smoke: grouped target, draft review, conflict windows, dual guard, native-work signals, recovery and capsule OK"
        );
        app.exit(0);
    } else {
        eprintln!(
            "pacer ui smoke: failed ({})",
            stage.as_deref().unwrap_or("unknown")
        );
        app.exit(2);
    }
    Ok(())
}
struct Now(i64);
impl codex_pacer_core::scheduler::Clock for Now {
    fn now_seconds(&self) -> i64 {
        self.0
    }
}
#[tauri::command]
fn demo_enabled(demo: State<'_, Demo>) -> bool {
    demo.0
}
#[tauri::command]
fn fixture_directory(
    state: State<'_, Core>,
    epoch: Epoch,
) -> Result<Vec<codex_pacer_core::directory::Conversation>, &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "unavailable")?
        .fixture_directory(&epoch)
        .map_err(code)
}
#[tauri::command]
fn get_plans(
    state: State<'_, Core>,
    epoch: Epoch,
) -> Result<Vec<codex_pacer_core::plans::Plan>, &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .plans(&epoch)
        .map_err(code)
}
#[tauri::command]
fn schedule(
    state: State<'_, Core>,
    epoch: Epoch,
    id: String,
    version: i64,
    deadline: codex_pacer_core::plans::Deadline,
    queued: bool,
) -> Result<(), &'static str> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "invalid_clock")?
        .as_secs();
    let now = Now(i64::try_from(now).map_err(|_| "invalid_clock")?);
    let mut r = state.0.lock().map_err(|_| "core_unavailable")?;
    let directory = r.fixture_directory(&epoch).map_err(code)?;
    let target = r
        .snapshot()
        .map_err(code)?
        .tasks
        .into_iter()
        .find(|t| t.id == id && t.version == version)
        .ok_or("task_changed")?
        .target;
    if !directory.iter().any(|c| c.id == target) {
        return Err("invalid_input");
    }
    use codex_pacer_core::plans::Deadline;
    if matches!(deadline, Deadline::Five { .. } | Deadline::Week { .. }) {
        let sample = r
            .fresh_quota(&epoch, now.0)
            .map_err(code)?
            .ok_or("reset_changed_review_again")?;
        let (bucket, expected, cycle) = match deadline {
            Deadline::Five { cycle, expected } => (sample.five, expected, cycle),
            Deadline::Week { cycle, expected } => (sample.week, expected, cycle),
            _ => unreachable!(),
        };
        if bucket.cycle != Some(cycle) || bucket.reset != expected {
            return Err("reset_changed_review_again");
        }
    }
    r.schedule(&epoch, &id, version, deadline, queued, &now)
        .map_err(code)
}
#[tauri::command]
fn pause_plan(
    state: State<'_, Core>,
    epoch: Epoch,
    id: String,
    version: i64,
    paused: bool,
) -> Result<(), &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .pause_plan_at(&epoch, &id, version, paused, background::now())
        .map_err(code)
}
fn code(e: Error) -> &'static str {
    match e {
        Error::Stale => "stale_binding",
        Error::NotReady => "not_ready",
        Error::Invalid => "invalid_input",
        Error::Conflict => "task_changed",
        Error::Storage => "storage_error",
        Error::Incompatible => "incompatible_database",
    }
}
#[tauri::command]
fn get_snapshot(state: State<'_, Core>) -> Result<Snapshot, &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .snapshot()
        .map_err(code)
}
#[tauri::command]
fn get_body(state: State<'_, Core>, epoch: Epoch, id: String) -> Result<String, &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .body(&epoch, &id)
        .map_err(code)
}
// Legacy commands share the same target provenance contract as the reviewed editor.
fn checked_target(r: &Runtime, epoch: &Epoch, target: &str) -> Result<(), &'static str> {
    if !r
        .fixture_directory(epoch)
        .map_err(code)?
        .iter()
        .any(|c| c.id == target)
    {
        return Err("invalid_input");
    }
    Ok(())
}
#[tauri::command]
fn create_task(
    state: State<'_, Core>,
    epoch: Epoch,
    id: String,
    target: String,
    body: String,
) -> Result<(), &'static str> {
    let r = state.0.lock().map_err(|_| "core_unavailable")?;
    checked_target(&r, &epoch, &target)?;
    r.create(&epoch, &id, &target, &body).map_err(code)
}
#[tauri::command]
fn edit_task(
    state: State<'_, Core>,
    epoch: Epoch,
    id: String,
    version: i64,
    target: String,
    body: String,
) -> Result<(), &'static str> {
    let r = state.0.lock().map_err(|_| "core_unavailable")?;
    checked_target(&r, &epoch, &target)?;
    r.edit(&epoch, &id, version, &target, &body).map_err(code)
}
#[tauri::command]
fn remove_task(
    state: State<'_, Core>,
    epoch: Epoch,
    id: String,
    version: i64,
) -> Result<(), &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .remove(&epoch, &id, version)
        .map_err(code)
}
fn main() {
    #[cfg(windows)]
    if std::env::args().any(|s| s == "--bridge-smoke") {
        match bridge::host().and_then(bridge::poll) {
            Ok(v) => println!(
                "Desktop account and quota verified. Directory has targets: {}",
                !v.threads.is_empty()
            ),
            Err(reason) => {
                eprintln!("Read-only bridge check failed: {reason}");
                std::process::exit(2);
            }
        }
        return;
    }
    let bg_smoke = std::env::args().any(|s| s == "--background-smoke");
    let persistent = std::env::args().any(|s| s == "--demo-saved");
    let smoke = std::env::args().skip(1).any(|s| s == "--ui-smoke");
    let demo = bg_smoke || persistent || smoke || std::env::args().skip(1).any(|s| s == "--demo");
    let usage_check = !demo && std::env::args().any(|s| s == "--usage-smoke");
    let panel_check_mode = !demo && !usage_check && std::env::args().any(|s| s == "--panel-smoke");
    let mut ctx = tauri::generate_context!();
    for w in &mut ctx.config_mut().app.windows {
        #[cfg(windows)]
        if !(smoke || bg_smoke || usage_check || panel_check_mode) {
            // Tao reapplies its cached window styles on show and focus.
            // Keep decorations off while allowing native borderless resizing
            // handled by panelSubclassProc in native/windows/panel.cpp.
            w.decorations = false;
            w.resizable = true;
            w.shadow = true;
            w.skip_taskbar = true;
        }
        w.visible = false;
        w.focus = false;
        // Only the invisible UI harness needs JS to run continuously. Normal hidden
        // windows retain system energy-saving behavior; background service is Rust.
        if smoke || usage_check || panel_check_mode {
            w.background_throttling =
                Some(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
        }
    }
    if smoke || bg_smoke || usage_check || panel_check_mode {
        // This watchdog belongs only to this disposable test process.
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(60));
            eprintln!("Pacer WebView check timed out");
            std::process::exit(3);
        });
    }
    tauri::Builder::default()
        .manage(Demo(demo))
        .manage(live::Service::default())
        .manage(usage::Check(usage_check))
        .manage(PanelCheck(panel_check_mode))
        .manage(power::Power(Mutex::new(power::Idle::new(
            demo,
            !demo || persistent,
        ))))
        .manage(background::Service(Mutex::new(background::Host::default())))
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                capsule::collapse(window.app_handle());
                if bg_smoke {
                    let core = window.state::<Core>();
                    let mut r = core.0.lock().unwrap();
                    let e = r.snapshot().unwrap().epoch;
                    if r.create(&e, "background-smoke", "演示对话-A", "synthetic")
                        .is_ok()
                    {
                        r.schedule(
                            &e,
                            "background-smoke",
                            1,
                            codex_pacer_core::plans::Deadline::After { seconds: 1 },
                            false,
                            &Now(background::now()),
                        )
                        .unwrap();
                    }
                }
            }
        })
        .manage(Smoke(smoke))
        .setup(move |app| {
            let store = if usage_check
                || panel_check_mode
                || (demo && (!persistent || smoke || bg_smoke))
            {
                Store::memory().map_err(|e| std::io::Error::other(code(e)))?
            } else {
                let base = app.path().app_local_data_dir()?;
                std::fs::create_dir_all(&base)?;
                let dir = base.join(if persistent {
                    "fixture-demo"
                } else {
                    "private"
                });
                // Do not migrate a database still held by an older running actor.
                let lock = saved_lock::acquire(&dir)?;
                let store =
                    Store::open_private(&dir).map_err(|e| std::io::Error::other(code(e)))?;
                app.manage(lock);
                store
            };
            let mut runtime = Runtime::new(store);
            if demo {
                let probe = runtime.observe_desktop(true);
                let epoch = runtime
                    .confirm_identity(&probe, "fixture-only")
                    .map_err(|e| std::io::Error::other(code(e)))?;
                runtime
                    .finish_sync(&epoch)
                    .map_err(|e| std::io::Error::other(code(e)))?;
            }
            let epoch = runtime
                .snapshot()
                .map_err(|e| std::io::Error::other(code(e)))?
                .epoch;
            if demo {
                let config = runtime
                    .restore_fixture_config(&epoch)
                    .map_err(|e| std::io::Error::other(code(e)))?;
                app.state::<background::Service>()
                    .0
                    .lock()
                    .map_err(|_| std::io::Error::other("unavailable"))?
                    .bind(epoch.clone(), config);
                if !smoke && !bg_smoke {
                    guarddesk::check_access();
                }
            }
            app.manage(Core(Mutex::new(runtime)));
            power::observe(app.handle().clone());
            capsule::start(
                app.handle().clone(),
                demo,
                (!demo || persistent) && !panel_check_mode && !usage_check,
                smoke || bg_smoke || panel_check_mode || usage_check,
            );
            if demo {
                background::start(app.handle().clone(), epoch, bg_smoke);
            }
            if bg_smoke {
                let w = app
                    .get_webview_window("main")
                    .ok_or_else(|| std::io::Error::other("no main window"))?;
                std::thread::spawn(move || {
                    let _ = w.close();
                });
            }
            if !demo {
                lifecycle::start(app.handle().clone());
                if !usage_check {
                    live::start(app.handle().clone());
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            capsule::take_panel_action,
            capsule::set_panel_editing,
            capsule::panel_add_enabled,
            capsule::panel_check_minimized,
            capsule::panel_check_hidden,
            capsule::panel_check_minimize,
            capsule::panel_press_add,
            capsule::panel_is_front,
            panel_check,
            finish_panel_check,
            live::live_save,
            live::live_refresh,
            live::live_view,
            live::live_ack,
            live::live_cancel,
            live::live_history,
            live::live_history_detail,
            live::live_limits,
            usage::read_cli_usage,
            usage::usage_test,
            usage::finish_usage_test,
            get_snapshot,
            get_body,
            create_task,
            edit_task,
            remove_task,
            demo_enabled,
            get_plans,
            schedule,
            pause_plan,
            smoke_mark,
            smoke_nap,
            smoke_enabled,
            finish_smoke,
            refresh_quota,
            quota_recovery,
            acknowledge_native,
            set_native_pref,
            simulate_native_started,
            inspect_rules,
            fixture_directory,
            fixture_report,
            save_editor,
            task_action,
            fixture_settings,
            fixture_set_rules,
            fixture_set_inputs,
            fixture_guard_reply,
            fixture_enable_notifications,
            capsule_prefs,
            set_capsule_prefs,
            capsule_theme,
            set_capsule_theme,
            capsule_locale,
            set_capsule_locale,
            capsule_smoke,
            idle_status,
            set_idle
        ])
        .build(ctx)
        .expect("Pacer desktop initialization failed")
        .run(move |app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = &event {
                let pending = app
                    .try_state::<Core>()
                    .and_then(|c| c.0.lock().ok()?.has_unfinished().ok())
                    .unwrap_or(true);
                if !smoke && !bg_smoke && pending && !power::confirm_quit() {
                    api.prevent_exit();
                    return;
                }
                if let Some(power) = app.try_state::<power::Power>() {
                    if let Ok(mut p) = power.0.lock() {
                        p.update(false);
                    }
                }
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                capsule::present(app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, INVOKE_KEY};
    #[test]
    fn native_ipc_roundtrip_rejects_stale_client_after_switch() {
        let app = mock_builder()
            .manage(Core(Mutex::new(Runtime::new(Store::memory().unwrap()))))
            .invoke_handler(tauri::generate_handler![
                get_snapshot,
                get_body,
                create_task,
                edit_task,
                remove_task,
                demo_enabled,
                get_plans,
                schedule,
                pause_plan
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let view = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let invoke = |cmd: &str, body: Value| {
            get_ipc_response(
                &view,
                tauri::webview::InvokeRequest {
                    cmd: cmd.into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: if cfg!(windows) {
                        "http://tauri.localhost"
                    } else {
                        "tauri://localhost"
                    }
                    .parse()
                    .unwrap(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|v| v.deserialize::<Value>().unwrap())
        };
        let s = invoke("get_snapshot", json!({})).unwrap();
        assert_eq!(s["mode"], "Standby");
        let draft = |epoch: &Value| json!({"id":"fixture","target":"演示对话-A","body":"synthetic","epoch":epoch});
        assert_eq!(
            invoke("create_task", draft(&s["epoch"])).unwrap_err(),
            json!("not_ready")
        );
        let bind = |k: &str| {
            let core = app.state::<Core>();
            let mut r = core.0.lock().unwrap();
            let p = r.observe_desktop(true);
            let e = r.confirm_identity(&p, k).unwrap();
            r.finish_sync(&e).unwrap();
        };
        bind("fixture-only");
        let a = invoke("get_snapshot", json!({})).unwrap();
        let mut wrong = draft(&a["epoch"]);
        wrong["target"] = json!("方案复核");
        assert_eq!(
            invoke("create_task", wrong).unwrap_err(),
            json!("invalid_input")
        );
        invoke("create_task", draft(&a["epoch"])).unwrap();
        assert_eq!(invoke("edit_task",json!({"epoch":a["epoch"],"id":"fixture","version":1,"target":"unknown-id","body":"synthetic"})).unwrap_err(),json!("invalid_input"));
        assert_eq!(invoke("schedule",json!({"epoch":a["epoch"],"id":"fixture","version":1,"deadline":{"kind":"five","cycle":1,"expected":200},"queued":false})).unwrap_err(),json!("reset_changed_review_again"));
        assert_eq!(
            invoke("get_body", json!({"id":"fixture","epoch":a["epoch"]})).unwrap(),
            json!("synthetic")
        );
        invoke("schedule",json!({"id":"fixture","version":1,"epoch":a["epoch"],"deadline":{"kind":"after","seconds":30},"queued":false})).unwrap();
        let plans = invoke("get_plans", json!({"epoch":a["epoch"]})).unwrap();
        assert_eq!(plans[0]["kind"], "relative");
        invoke(
            "pause_plan",
            json!({"id":"fixture","version":2,"epoch":a["epoch"],"paused":true}),
        )
        .unwrap();
        assert_eq!(
            invoke("get_plans", json!({"epoch":a["epoch"]})).unwrap()[0]["paused"],
            true
        );
        bind("B");
        let b = invoke("get_snapshot", json!({})).unwrap();
        assert_eq!(b["tasks"], json!([]));
        assert_eq!(
            invoke("get_body", json!({"id":"fixture","epoch":a["epoch"]})).unwrap_err(),
            json!("stale_binding")
        );
        assert_eq!(
            invoke("get_body", json!({"id":"fixture","epoch":b["epoch"]})).unwrap_err(),
            json!("task_changed")
        );
    }
}
