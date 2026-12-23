use super::{
    background::{minute, now, Service},
    code, Core, Smoke,
};
use codex_pacer_core::{native_work::ResultKind, Epoch};
use tauri::{Manager, State};
#[tauri::command]
pub fn set_native_pref(
    core: State<'_, Core>,
    epoch: Epoch,
    ask_again: bool,
) -> Result<(), &'static str> {
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    r.require_fixture(&epoch).map_err(code)?;
    r.set_native_pref(&epoch, ask_again).map_err(code)
}
#[tauri::command]
pub fn simulate_native_started(
    app: tauri::AppHandle,
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
) -> Result<ResultKind, &'static str> {
    let result = {
        let h = host.0.lock().map_err(|_| "unavailable")?;
        h.check(&epoch)?;
        let mut r = core.0.lock().map_err(|_| "unavailable")?;
        let n = now();
        let seq = r.next_fixture_event(&epoch).map_err(code)?;
        r.fixture_native_started(
            &epoch,
            seq,
            "演示对话-A",
            &h.config,
            n,
            minute(n).ok_or("invalid_clock")?,
        )
        .map_err(code)?
    };
    if result == ResultKind::Asked && !app.state::<Smoke>().0 {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
        }
    }
    Ok(result)
}
#[tauri::command]
pub fn acknowledge_native(
    core: State<'_, Core>,
    host: State<'_, Service>,
    epoch: Epoch,
    seq: u64,
) -> Result<(), &'static str> {
    let h = host.0.lock().map_err(|_| "unavailable")?;
    h.check(&epoch)?;
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    let n = now();
    r.acknowledge_native(&epoch, seq, &h.config, n, minute(n).ok_or("invalid_clock")?)
        .map_err(code)
}
