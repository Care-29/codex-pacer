use codex_pacer_core::{Epoch, Error, Runtime, Snapshot, Store};
use std::sync::Mutex;
use tauri::{Manager, State};

struct Core(Mutex<Runtime>);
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
#[tauri::command]
fn create_task(
    state: State<'_, Core>,
    epoch: Epoch,
    id: String,
    target: String,
    body: String,
) -> Result<(), &'static str> {
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .create(&epoch, &id, &target, &body)
        .map_err(code)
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
    state
        .0
        .lock()
        .map_err(|_| "core_unavailable")?
        .edit(&epoch, &id, version, &target, &body)
        .map_err(code)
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
    tauri::Builder::default()
        .setup(|app| {
            let base = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&base)?;
            let store = Store::open_private(&base.join("private"))
                .map_err(|e| std::io::Error::other(code(e)))?;
            app.manage(Core(Mutex::new(Runtime::new(store))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_body,
            create_task,
            edit_task,
            remove_task
        ])
        .run(tauri::generate_context!())
        .expect("Pacer desktop initialization failed");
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
                remove_task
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
                    url: "tauri://localhost".parse().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: INVOKE_KEY.into(),
                },
            )
            .map(|v| v.deserialize::<Value>().unwrap())
        };
        let s = invoke("get_snapshot", json!({})).unwrap();
        assert_eq!(s["mode"], "Standby");
        let draft = |epoch: &Value| json!({"id":"fixture","target":"room","body":"synthetic","epoch":epoch});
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
        bind("A");
        let a = invoke("get_snapshot", json!({})).unwrap();
        invoke("create_task", draft(&a["epoch"])).unwrap();
        assert_eq!(
            invoke("get_body", json!({"id":"fixture","epoch":a["epoch"]})).unwrap(),
            json!("synthetic")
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
