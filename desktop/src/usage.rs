//! Bounded stdio transport and the isolated read-only diagnostic.
use super::{Core, Demo};
use codex_pacer_core::{
    quota::{diagnostic, Diagnostic},
    Epoch, Mode,
};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    process::Stdio,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{Manager, State};

type Result<T> = std::result::Result<T, &'static str>;
#[cfg(target_os = "macos")]
const CLI: &str =
    "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex";
static READING: Mutex<()> = Mutex::new(());
#[cfg(target_os = "macos")]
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

// Never propagate or log the server's raw error, which can contain private data.
fn rpc_error(method: &str, error: &Value) -> &'static str {
    // Only protocol-level absence/incompatible parameters may enable the
    // legacy directory path. Network, authentication, timeout and malformed
    // responses must not silently broaden the displayed directory.
    if method == "thread/list" && matches!(error["code"].as_i64(), Some(-32601 | -32602)) {
        return "directory_unsupported";
    }
    if !matches!(method, "account/read" | "account/rateLimits/read") {
        return "read_failed";
    }
    let status = error["data"]["statusCode"]
        .as_i64()
        .or_else(|| error["data"]["httpStatusCode"].as_i64())
        .or_else(|| error["code"].as_i64());
    let message = error["message"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let has = |patterns: &[&str]| patterns.iter().any(|s| message.contains(s));
    let http = |code: &str| {
        message
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| part == code)
    };
    if matches!(status, Some(401 | 403))
        || has(&[
            "unauthorized",
            "forbidden",
            "not logged in",
            "authentication",
            "invalid token",
            "token expired",
        ])
        || http("401")
        || http("403")
    {
        "login"
    } else if status == Some(429) || has(&["too many requests"]) || http("429") {
        "rate_limited"
    } else if matches!(status, Some(500..=599)) || has(&["bad gateway", "service unavailable"]) {
        "service_unavailable"
    } else if status == Some(408) || has(&["timed out", "timeout", "deadline exceeded"]) {
        // Distinguish server-returned failure from our own total deadline.
        // Only fixed method names are classified; never expose the raw response.
        if method == "account/read" {
            "read_timeout_account"
        } else {
            "read_timeout_quota"
        }
    } else if has(&[
        "econnreset",
        "econnrefused",
        "connection reset",
        "connection refused",
        "network",
        "dns",
        "tls",
        "certificate",
        "error sending request",
        "failed to connect",
        "proxy",
    ]) {
        "network_error"
    } else if method == "account/read" {
        "identity_unavailable"
    } else {
        "read_failed"
    }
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
            if let Some(error) = msg.get("error") {
                // A queue RPC error is observable but cannot prove non-delivery.
                return Err(if method == "thread/queue/add" {
                    "queue_rpc_error"
                } else {
                    rpc_error(method, error)
                });
            }
            if id == 1 {
                writeln!(input, "{}", json!({"method":"initialized","params":{}}))
                    .map_err(|_| "read_failed")?;
            }
            return msg.get("result").cloned().ok_or("read_failed");
        }
    };
    let _init = call(
        1,
        "initialize",
        json!({"clientInfo":{"name":"codex_pacer","title":"Codex Pacer","version":"0.1.0"},"capabilities":{"experimentalApi":true}}),
    )?;
    #[cfg(all(windows, not(test)))]
    if _init["codexHome"]
        .as_str()
        .and_then(|s| std::fs::canonicalize(s).ok())
        != Some(crate::windows::home()?.canonicalize().map_err(|_| "home")?)
    {
        return Err("desktop_changed");
    }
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
    #[cfg(target_os = "macos")]
    unsafe {
        PacerExistingCodexPID()
    }
    #[cfg(windows)]
    {
        crate::windows::pid()
    }
}
pub fn server<T: Send + 'static>(
    work: impl FnOnce(std::process::ChildStdin, std::process::ChildStdout) -> Result<T> + Send + 'static,
) -> Result<T> {
    server_checked(work, || Ok(()))
}

// During a slow read, keep checking the local desktop identity. This hook
// is used only by the read-only poll, never to cancel a queue submission.
pub fn server_checked<T: Send + 'static>(
    work: impl FnOnce(std::process::ChildStdin, std::process::ChildStdout) -> Result<T> + Send + 'static,
    check: impl Fn() -> Result<()>,
) -> Result<T> {
    let _guard = READING.try_lock().map_err(|_| "in_progress")?;
    let pid = desktop_pid();
    if pid <= 0 {
        return Err("desktop_unavailable");
    }
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new(CLI);
    #[cfg(target_os = "macos")]
    command.current_dir("/");
    #[cfg(windows)]
    let mut command = crate::windows::server_command(pid)?;
    let mut child = command
        .args(["app-server", "--listen", "stdio://"])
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
    let result = wait_reply(&rx, Instant::now() + Duration::from_secs(35), check);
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
    if desktop_pid() != pid {
        return Err("desktop_changed");
    }
    result
}
fn wait_reply<T>(
    rx: &std::sync::mpsc::Receiver<Result<T>>,
    deadline: Instant,
    check: impl Fn() -> Result<()>,
) -> Result<T> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("read_timeout_local");
        }
        match rx.recv_timeout(remaining.min(Duration::from_secs(1))) {
            Ok(value) => return value,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err("read_failed"),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => check()?,
        }
    }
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
        let actual = connected(&mut Vec::new(), &wire[..], |rpc| {
            rpc(8, "thread/queue/add", json!({}))
        });
        assert_eq!(actual.unwrap_err(), "queue_rpc_error");
    }
    #[test]
    fn transport_errors_expose_only_classified_causes() {
        for (message, expected) in [
            ("TLS connection reset", "network_error"),
            ("request timed out", "read_timeout_quota"),
            ("unauthorized network request", "login"),
            ("service unavailable", "service_unavailable"),
            ("unclassified", "read_failed"),
        ] {
            assert_eq!(
                rpc_error("account/rateLimits/read", &json!({"message":message})),
                expected
            );
        }
        assert_eq!(
            rpc_error("account/read", &json!({})),
            "identity_unavailable"
        );
        assert_eq!(
            rpc_error(
                "account/rateLimits/read",
                &json!({"data":{"statusCode":429}})
            ),
            "rate_limited"
        );
        assert_eq!(
            rpc_error("thread/queue/add", &json!({"message":"timeout"})),
            "read_failed"
        );
    }
    #[test]
    fn local_deadline_and_server_timeout_are_distinct() {
        assert_eq!(
            rpc_error("account/read", &json!({"message":"request timed out"})),
            "read_timeout_account"
        );
        let (tx, rx) = std::sync::mpsc::channel::<Result<()>>();
        assert_eq!(
            wait_reply(&rx, Instant::now(), || Ok(())),
            Err("read_timeout_local")
        );
        tx.send(Err("read_timeout_quota")).unwrap();
        assert_eq!(
            wait_reply(&rx, Instant::now() + Duration::from_secs(1), || Ok(())),
            Err("read_timeout_quota")
        );
        let wire = b"{\"id\":1,\"result\":{}}\n{\"id\":3,\"error\":{\"message\":\"request timed out synthetic private details\"}}\n";
        assert_eq!(
            connected(&mut Vec::new(), &wire[..], |rpc| rpc(
                3,
                "account/rateLimits/read",
                json!({})
            ))
            .unwrap_err(),
            "read_timeout_quota"
        );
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
