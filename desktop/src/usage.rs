//! Bounded stdio transport and the isolated read-only diagnostic.
use super::{Core, Demo};
use codex_pacer_core::{
    quota::{diagnostic, Diagnostic},
    Epoch, Mode,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{Manager, State};

type Result<T> = std::result::Result<T, &'static str>;
const CLI: &str =
    "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex";
static READING: Mutex<()> = Mutex::new(());
extern "C" {
    fn PacerExistingCodexPID() -> i32;
}

pub fn sanitize(a: &Value, b: &Value, first: &Value, last: &Value, now: i64) -> Result<Diagnostic> {
    let identity = |v: &Value| {
        v["account"]["type"] == "chatgpt"
            && v["userId"].as_str().is_some_and(|u| !u.trim().is_empty())
    };
    if !identity(a)
        || !identity(b)
        || a["userId"] != b["userId"]
        || !first["accountId"]
            .as_str()
            .is_some_and(|id| !id.trim().is_empty())
        || first["accountId"] != last["accountId"]
    {
        return Err("identity_unavailable");
    }
    diagnostic(first, now).map_err(|_| "quota_unavailable")?;
    diagnostic(last, now).map_err(|_| "quota_unavailable")
}

pub type Rpc<'a> = dyn FnMut(u32, &str, Value) -> Result<Value> + 'a;
pub fn connected<T>(
    input: &mut impl Write,
    output: impl Read,
    work: impl FnOnce(&mut Rpc) -> Result<T>,
) -> Result<T> {
    let mut reader = BufReader::new(output.take(4 * 1024 * 1024));
    // Callers select fixed methods. All arguments are serialized as JSON.
    let mut call = |id: u32, method: &str, params: Value| -> Result<Value> {
        writeln!(
            input,
            "{}",
            json!({"id":id,"method":method,"params":params})
        )
        .map_err(|_| "read_failed")?;
        input.flush().map_err(|_| "read_failed")?;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).map_err(|_| "read_failed")? == 0 {
                return Err("read_failed");
            }
            let msg: Value = serde_json::from_str(&line).map_err(|_| "read_failed")?;
            if msg.get("method").is_some() || msg["id"] != id {
                continue;
            }
            if msg.get("error").is_some() {
                // A queue RPC error is observable but cannot prove non-delivery.
                return Err(if method == "thread/queue/add" { "queue_rpc_error" } else { "read_failed" });
            }
            if id == 1 {
                writeln!(input, "{}", json!({"method":"initialized","params":{}}))
                    .map_err(|_| "read_failed")?;
            }
            return msg.get("result").cloned().ok_or("read_failed");
        }
    };
    call(
        1,
        "initialize",
        json!({"clientInfo":{"name":"codex_pacer","title":"Codex Pacer","version":"0.1.0"},"capabilities":{"experimentalApi":true}}),
    )?;
    work(&mut call)
}
fn exchange(input: &mut impl Write, output: impl Read) -> Result<Diagnostic> {
    connected(input, output, |call| {
        let who = json!({"refreshToken":false});
        let limits = json!({"excludeResetCreditDetails":true});
        let a = call(2, "account/read", who.clone())?;
        if a["account"]["type"] != "chatgpt" {
            return Err("identity_unavailable");
        }
        let first = call(3, "account/rateLimits/read", limits.clone())?;
        let last = call(4, "account/rateLimits/read", limits)?;
        let b = call(5, "account/read", who)?;
        sanitize(&a, &b, &first, &last, super::background::now())
    })
}

pub fn desktop_pid() -> i32 {
    unsafe { PacerExistingCodexPID() }
}
pub fn server<T: Send + 'static>(
    work: impl FnOnce(std::process::ChildStdin, std::process::ChildStdout) -> Result<T> + Send + 'static,
) -> Result<T> {
    let _guard = READING.try_lock().map_err(|_| "in_progress")?;
    let pid = unsafe { PacerExistingCodexPID() };
    if pid <= 0 {
        return Err("desktop_unavailable");
    }
    let mut child = Command::new(CLI)
        .args(["app-server", "--listen", "stdio://"])
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "cli_unavailable")?;
    let input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work(input, output));
    });
    let result = rx
        .recv_timeout(Duration::from_secs(35))
        .unwrap_or(Err("read_timeout"));
    // Only reap the private pipe child. No signals to the desktop or a shared server.
    let until = Instant::now() + Duration::from_secs(2);
    while !matches!(child.try_wait(), Ok(Some(_))) {
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if unsafe { PacerExistingCodexPID() } != pid {
        return Err("desktop_changed");
    }
    result
}
fn sample() -> Result<Diagnostic> {
    let data = server(|mut input, output| exchange(&mut input, output))?;
    let n = super::background::now();
    if n < data.at
        || n - data.at >= codex_pacer_core::quota::TTL
        || data.five_reset.min(data.week_reset) <= n
    {
        return Err("quota_unavailable");
    }
    Ok(data)
}

#[tauri::command]
pub async fn read_cli_usage(app: tauri::AppHandle, epoch: Epoch) -> Result<Diagnostic> {
    let check = || {
        if app.state::<Demo>().0 {
            return Err("not_available");
        }
        let snap = app
            .state::<Core>()
            .0
            .lock()
            .map_err(|_| "unavailable")?
            .snapshot()
            .map_err(super::code)?;
        if snap.mode != Mode::Unbound || snap.epoch != epoch {
            return Err("desktop_changed");
        }
        Ok(())
    };
    check()?;
    let data = tauri::async_runtime::spawn_blocking(sample)
        .await
        .map_err(|_| "read_failed")??;
    check()?;
    Ok(data)
}

pub struct Check(pub bool);
#[tauri::command]
pub fn usage_test(s: State<'_, Check>) -> bool {
    s.0
}
#[tauri::command]
pub fn finish_usage_test(app: tauri::AppHandle, s: State<'_, Check>, ok: bool) {
    if s.0 {
        println!("Read-only usage WebView check: {ok}");
        app.exit(if ok { 0 } else { 2 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_rpc_error_is_classified_without_raw_response() {
        let wire=b"{\"id\":1,\"result\":{}}\n{\"id\":8,\"error\":{\"message\":\"synthetic private error text\"}}\n";
        let actual=connected(&mut Vec::new(),&wire[..],|rpc|rpc(8,"thread/queue/add",json!({})));
        assert_eq!(actual.unwrap_err(),"queue_rpc_error");
    }
    fn wire() -> Value {
        json!({"accountId":"synthetic-owner","rateLimits":{"primary":{"windowDurationMins":10080,"usedPercent":90,"resetsAt":200},"secondary":{"windowDurationMins":300,"usedPercent":25,"resetsAt":190}}})
    }
    fn who() -> Value {
        json!({"account":{"type":"chatgpt"},"userId":"synthetic-user"})
    }
    #[test]
    fn exchange_only_uses_read_methods_and_rejects_rpc_errors() {
        let mut limits = wire();
        for name in ["primary", "secondary"] {
            limits["rateLimits"][name]["resetsAt"] = json!(super::super::background::now() + 3600);
        }
        let replies = [json!({}), who(), limits.clone(), limits, who()]
            .into_iter()
            .enumerate()
            .map(|(i, result)| json!({"id": i + 1, "result": result}).to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let mut input = Vec::new();
        assert!(exchange(&mut input, replies.as_bytes()).is_ok());
        let requests: Vec<Value> = std::str::from_utf8(&input)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(
            requests
                .iter()
                .map(|v| v["method"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "initialize",
                "initialized",
                "account/read",
                "account/rateLimits/read",
                "account/rateLimits/read",
                "account/read"
            ]
        );
        for i in [2, 5] {
            assert_eq!(requests[i]["params"], json!({"refreshToken": false}));
        }
        let bad = br#"{"id":1,"error":{"message":"synthetic"}}"#;
        assert!(matches!(
            exchange(&mut Vec::new(), &bad[..]),
            Err("read_failed")
        ));
    }

    #[test]
    fn read_only_rejects_identity_changes_and_stale_data() {
        let mut changed = wire();
        changed["accountId"] = json!("other");
        assert!(sanitize(&who(), &who(), &wire(), &changed, 100).is_err());
        let mut b = who();
        b["userId"] = json!("other");
        assert!(sanitize(&who(), &b, &wire(), &wire(), 100).is_err());
        assert!(sanitize(&who(), &who(), &wire(), &wire(), 190).is_err());
    }
    #[test]
    fn diagnostic_never_serializes_ids_or_permissions() {
        let data = sanitize(&who(), &who(), &wire(), &wire(), 100).unwrap();
        assert_eq!((data.five, data.week), (75., 10.));
        assert_eq!((data.five_reset, data.week_reset), (190, 200));
        let v = serde_json::to_value(data).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 5);
        assert!(!v.to_string().contains("synthetic"));
    }
}
