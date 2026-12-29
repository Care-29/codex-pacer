//! Desktop account evidence + bounded private stdio transport.
//! Only queue/add writes to Codex. Never start a GUI or resume a thread.
use crate::{
    background::now,
    usage::{self, Rpc},
};
use codex_pacer_core::{quota::Diagnostic, Attempt};
use rusqlite::{params, Connection, OpenFlags};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Duration;
pub type Res<T> = Result<T, &'static str>;
mod rpc_directory;
pub mod sidebar;

#[derive(Clone, PartialEq, Eq)]
pub struct Identity {
    pid: i32,
    user: String,
    account: String,
}
impl Identity {
    pub fn partition(&self) -> String {
        let digest = Sha256::digest(json!([self.user, self.account]).to_string().as_bytes());
        use std::fmt::Write;
        let mut partition = String::from("desktop/");
        for byte in digest {
            let _ = write!(partition, "{byte:02x}");
        }
        partition
    }
}
#[derive(Clone, serde::Serialize)]
pub struct Thread {
    pub id: String,
    #[serde(skip)]
    cwd: String,
    // Filled only for display. Project roots can differ from the actual cwd.
    pub project: Option<String>,
    #[serde(skip)]
    history_project_id: Option<String>,
    #[serde(skip)]
    project_name: Option<String>,
    title: String,
    updated: i64,
}
pub struct Verified {
    pub owner: Identity,
    pub quota: Diagnostic,
    pub allowed: bool,
    pub threads: Vec<Thread>,
}

fn db(file: &str) -> Res<Connection> {
    #[cfg(windows)]
    let path = crate::windows::home()?.join(file);
    #[cfg(unix)]
    let path = std::path::PathBuf::from(std::env::var_os("HOME").ok_or("home")?)
        .join(".codex")
        .join(file);
    let c = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|_| "desktop_index")?;
    c.busy_timeout(Duration::from_millis(250))
        .map_err(|_| "desktop_index")?;
    Ok(c)
}
fn identity(pid: i32, checkpoint: &Value, projects: &Value) -> Res<Identity> {
    let who = &checkpoint["identity"];
    if pid <= 0 || checkpoint["version"] != 1 || who["isAuthenticated"] != true {
        return Err("login");
    }
    let user = who["userId"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("login")?;
    // Project preferences are historical. Never pick a "last" workspace among
    // several. Require a single account for this authenticated user and cross-
    // check the CLI and desktop thread owners before permitting a queue write.
    let mut accounts = std::collections::HashSet::new();
    for k in projects.as_object().ok_or("workspace")?.keys() {
        let key: Value = serde_json::from_str(k).map_err(|_| "workspace")?;
        if key[1] == user {
            accounts.insert(
                key[0]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("workspace")?
                    .to_string(),
            );
        }
    }
    if accounts.len() != 1 {
        return Err("workspace");
    }
    Ok(Identity {
        pid,
        user: user.to_owned(),
        account: accounts.into_iter().next().ok_or("workspace")?,
    })
}
fn with_host<T>(read: impl FnOnce(&Connection, Identity) -> Res<T>) -> Res<T> {
    let pid = usage::desktop_pid();
    if pid <= 0 {
        return Err("desktop_unavailable");
    }
    let mut c = db(".codex-global-state.sqlite")?;
    let tx = c.transaction().map_err(|_| "desktop_index")?;
    let setting = |name: &str| -> Res<Value> {
        let mut q = tx
            .prepare("SELECT value FROM settings WHERE key=?")
            .map_err(|_| "desktop_index")?;
        let v = q
            .query_row([name], |r| r.get::<_, String>(0))
            .map_err(|_| "login")?;
        serde_json::from_str(&v).map_err(|_| "desktop_index")
    };
    let owner = identity(
        pid,
        &setting("client-session-checkpoint")?,
        &setting("new-task-execution-by-account-project")?,
    )?;
    read(&tx, owner)
}
pub fn host() -> Res<Identity> {
    with_host(|_, owner| Ok(owner))
}
pub fn directory(owner: &Identity) -> Res<Vec<Thread>> {
    let c = db("state_5.sqlite")?;
    read_directory(&c, owner)
}

// The local database is an ownership index, not the primary UI directory.
// RPC account visibility is broader than strict creator/workspace ownership,
// and RPC does not expose the creator IDs. Share the exact ownership predicate
// between candidate enumeration and any compatibility metadata lookup.
const THREAD_SCOPE: &str = "creator_user_id=?1 AND creator_account_id=?2 AND originator='Codex Desktop'
               AND archived=0 AND attached_thread_parent_id IS NULL
               AND source='vscode' AND COALESCE(thread_source,'') NOT IN ('guardian_review','subagent')";

fn read_directory(c: &Connection, owner: &Identity) -> Res<Vec<Thread>> {
    let ambiguous:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM threads WHERE originator='Codex Desktop' AND creator_user_id=? AND creator_account_id IS NOT NULL AND creator_account_id<>?)",params![owner.user,owner.account],|r|r.get(0)).map_err(|_|"desktop_index")?;
    if ambiguous {
        return Err("workspace");
    }
    // Only ID and exact cwd prove the previously authorized target. Do not
    // select titles or updated metadata unless compatibility requires them.
    let mut q = c
        .prepare(&format!(
            "SELECT id,cwd FROM threads WHERE {THREAD_SCOPE} ORDER BY updated_at DESC,id"
        ))
        .map_err(|_| "desktop_index")?;
    let rows = q
        .query_map(params![owner.user, owner.account], |row| {
            Ok(Thread {
                id: row.get(0)?,
                cwd: row.get(1)?,
                project: None,
                history_project_id: None,
                project_name: None,
                title: String::new(),
                updated: 0,
            })
        })
        .map_err(|_| "desktop_index")?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|_| "desktop_index")
}

fn complete_labels(c: &Connection, owner: &Identity, rows: &mut [Thread]) -> Res<()> {
    // Missing RPC names and bounded/unsupported bulk listing can use the old
    // display metadata for exactly the account-bound candidates. No extra
    // chat is admitted by this lookup. Missing or changed rows fail closed.
    if rows.iter().any(|t| t.title.is_empty() || t.updated == 0) {
        let mut q = c
            .prepare(&format!(
                "SELECT substr(COALESCE(NULLIF(name,''),NULLIF(title,''),'未命名对话'),1,100),
                    updated_at FROM threads WHERE {THREAD_SCOPE} AND id=?3 AND cwd=?4"
            ))
            .map_err(|_| "desktop_index")?;
        for t in rows
            .iter_mut()
            .filter(|t| t.title.is_empty() || t.updated == 0)
        {
            let (title, at): (String, i64) = q
                .query_row(params![owner.user, owner.account, t.id, t.cwd], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .map_err(|_| "desktop_index")?;
            if t.title.is_empty() {
                t.title = title;
            }
            if t.updated == 0 {
                t.updated = at;
            }
        }
    }
    rows.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
    Ok(())
}

fn verify(rpc: &mut Rpc, owner: Identity) -> Res<Verified> {
    let who = json!({"refreshToken":false});
    let limits = json!({"excludeResetCreditDetails":true});
    let a = rpc(2, "account/read", who.clone())?;
    if a["account"]["type"] != "chatgpt" || a["userId"] != owner.user {
        return Err("login");
    }
    let first = rpc(3, "account/rateLimits/read", limits.clone())?;
    // Reject mismatches before any later timeout could mask them.
    if first["accountId"] != owner.account {
        return Err("workspace");
    }
    let last = rpc(4, "account/rateLimits/read", limits)?;
    if last["accountId"] != owner.account {
        return Err("workspace");
    }
    let b = rpc(5, "account/read", who)?;
    let quota = usage::sanitize(&a, &b, &first, &last, now())?;
    if host()? != owner {
        return Err("workspace");
    }
    let allowed = first["ordinaryUsageAllowed"] == true && last["ordinaryUsageAllowed"] == true;
    let threads = directory(&owner)?;
    Ok(Verified {
        owner,
        quota,
        allowed,
        threads,
    })
}
pub fn history_target(v: &Verified, target: &str) -> codex_pacer_core::history::TargetInfo {
    v.threads
        .iter()
        .find(|t| t.id == target)
        .map(|t| codex_pacer_core::history::TargetInfo {
            title: Some(t.title.clone()),
            project_id: t.history_project_id.clone().filter(|id| id.len() <= 1024),
            project_name: t
                .project_name
                .as_ref()
                .map(|name| name.chars().take(256).collect()),
        })
        .unwrap_or_default()
}
pub fn poll(owner: Identity) -> Res<Verified> {
    let expected = owner.clone();
    let mut v = usage::server_checked(
        move |mut input, out| {
            usage::connected(&mut input, out, |rpc| {
                let mut v = verify(rpc, owner)?;
                // The local index establishes ownership; the scoped App Server
                // listing is the primary source for current conversation metadata.
                // Never widen the allowed IDs to the RPC's account-visible history.
                v.threads = rpc_directory::refresh(rpc, v.threads)?;
                if v.threads
                    .iter()
                    .any(|t| t.title.is_empty() || t.updated == 0)
                {
                    let index = db("state_5.sqlite")?;
                    complete_labels(&index, &v.owner, &mut v.threads)?;
                }
                if host()? != v.owner {
                    return Err("changed");
                }
                Ok(v)
            })
        },
        || {
            if host()? == expected {
                Ok(())
            } else {
                Err("changed")
            }
        },
    )?;
    // Display-only project snapshot; absence of sidebar metadata does not
    // change the verified target list or dispatch eligibility.
    let _ = sidebar::load(&v.owner, &mut v.threads);
    // Keep ordinary directory semantics unchanged: project membership is only
    // returned to the UI after its current independent display read.
    for t in &mut v.threads {
        t.history_project_id = t.project.take();
    }
    if host()? != v.owner {
        return Err("changed");
    }
    Ok(v)
}
pub fn eligible(v: &Verified) -> bool {
    let n = now();
    v.allowed
        && v.quota.at <= n
        && n - v.quota.at < 30
        && v.quota.five_reset.min(v.quota.week_reset) > n
        && v.quota.five.min(v.quota.week) > 0.
}
fn receipt(result: &Value, client: &str, text: &str) -> bool {
    let item = &result["queuedSubmission"];
    item["id"].as_str().is_some_and(|s| !s.is_empty())
        && item["clientUserMessageId"] == client
        && item["input"].as_array().is_some_and(|items| {
            items.len() == 1 && items[0]["type"] == "text" && items[0]["text"] == text
        })
}
// The only callback that can provide message content must first commit a
// durable claim against the current epoch, exact version, plan and guard.
pub fn submit(
    owner: Identity,
    target: String,
    claim: impl FnOnce(&Verified) -> Res<(Attempt, String)> + Send + 'static,
) -> Res<(Attempt, String)> {
    usage::server(move |mut input, out| {
        usage::connected(&mut input, out, |rpc| {
            let v = verify(rpc, owner)?;
            if !eligible(&v) {
                return Err("quota");
            }
            let t = v.threads.iter().find(|t| t.id == target).ok_or("target")?;
            let page = rpc(
                6,
                "thread/list",
                json!({"currentAccountOnly":true,"includedThreadIds":[target],"archived":false,"useStateDbOnly":true,"limit":1}),
            ).map_err(|reason| if reason == "directory_unsupported" { "read_failed" } else { reason })?;
            let rows = page["data"].as_array().ok_or("target")?;
            if rows.len() != 1
                || !rpc_directory::target_matches(&rows[0], t)
                || page.get("nextCursor").is_some_and(|v| !v.is_null())
            {
                return Err("target");
            }
            let user = rpc(7, "account/read", json!({"refreshToken":false}))?;
            if user["account"]["type"] != "chatgpt"
                || user["userId"] != v.owner.user
                || host()? != v.owner
                || !eligible(&v)
            {
                return Err("login");
            }
            #[cfg(windows)]
            crate::windows::verify_instance(v.owner.pid)?;
            let (a, body) = claim(&v)?;
            if a.target != target || host()? != v.owner || !eligible(&v) {
                return Err("unknown");
            }
            let queue_id = queue(rpc, &a, &body)?;
            if host()? != v.owner {
                return Err("unknown");
            }
            Ok((a, queue_id))
        })
    })
}
pub(super) fn queue(rpc: &mut Rpc, a: &Attempt, body: &str) -> Res<String> {
    let result = rpc(
        8,
        "thread/queue/add",
        json!({"threadId":a.target,"clientUserMessageId":a.id,"input":[{"type":"text","text":body}]}),
    )?;
    if !receipt(&result, &a.id, body) {
        return Err("queue_receipt_mismatch");
    }
    // Only the verified queue item id is persisted, never the echoed body.
    let id = result["queuedSubmission"]["id"]
        .as_str()
        .ok_or("queue_receipt_mismatch")?;
    if id.len() > 1024 || id.trim().is_empty() || id.contains('\0') {
        return Err("queue_receipt_mismatch");
    }
    Ok(id.to_owned())
}
#[cfg(test)]
pub fn synthetic() -> Verified {
    Verified {
        owner: Identity {
            pid: 1,
            user: "u".into(),
            account: "a".into(),
        },
        allowed: true,
        quota: Diagnostic {
            at: now(),
            five: 50.,
            week: 65.,
            five_reset: now() + 500,
            week_reset: now() + 700,
        },
        threads: vec![Thread {
            id: "t".into(),
            cwd: "p".into(),
            project: None,
            history_project_id: None,
            project_name: None,
            title: "title".into(),
            updated: 1,
        }],
    }
}

#[cfg(test)]
pub fn other_owner() -> Identity {
    Identity {
        account: "different".into(),
        ..synthetic().owner
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_mismatch_precedes_any_later_timeout() {
        let result = verify(
            &mut |id, _, _| match id {
                2 => Ok(json!({"userId":"u", "account":{"type":"chatgpt"}})),
                3 => Ok(json!({"accountId":"other"})),
                _ => Err("read_timeout"),
            },
            synthetic().owner,
        );
        assert!(matches!(result, Err("workspace")));
    }
    #[test]
    fn desktop_targets_are_filtered_by_source_not_title() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE threads (
                id TEXT, cwd TEXT DEFAULT '/sample', name TEXT, title TEXT, updated_at INTEGER,
                creator_user_id TEXT DEFAULT 'u', creator_account_id TEXT DEFAULT 'a',
                originator TEXT DEFAULT 'Codex Desktop', archived INTEGER DEFAULT 0,
                attached_thread_parent_id TEXT, source TEXT, thread_source TEXT
             );
             INSERT INTO threads (id,name,title,updated_at,source,thread_source) VALUES
                ('chat','Guardian review','original',3,'vscode','user'),
                ('old',NULL,'original',1,'vscode',NULL),
                ('review',NULL,'other',5,'vscode','guardian_review'),
                ('agent',NULL,'other',6,'vscode','subagent'),
                ('legacy-agent',NULL,'other',7,'subagent',NULL);
             INSERT INTO threads (id,source,thread_source,archived,attached_thread_parent_id,creator_user_id) VALUES
                ('archived','vscode','user',1,NULL,'u'),
                ('child','vscode','user',0,'chat','u'),
                ('foreign','vscode','user',0,NULL,'someone-else');",
        )
        .unwrap();
        let owner = synthetic().owner;
        let mut rows = read_directory(&c, &owner).unwrap();
        assert!(rows.iter().all(|t| t.title.is_empty() && t.updated == 0));
        complete_labels(&c, &owner, &mut rows).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "chat");
        assert_eq!(rows[0].title, "Guardian review");
        assert_eq!(rows[1].id, "old");
        assert_eq!(rows[1].title, "original");
        // Only missing labels are read. A verified RPC name and timestamp win.
        rows[0].title = "server title".into();
        rows[0].updated = 10;
        rows[1].title.clear();
        rows[1].updated = 9;
        complete_labels(&c, &owner, &mut rows).unwrap();
        assert_eq!(rows[0].title, "server title");
        assert_eq!(rows[0].updated, 10);
        assert_eq!(rows[1].title, "original");
        assert_eq!(rows[1].updated, 9);
        rows[1].title.clear();
        c.execute(
            "UPDATE threads SET creator_account_id='changed' WHERE id='old'",
            [],
        )
        .unwrap();
        assert!(complete_labels(&c, &owner, &mut rows).is_err());
    }

    #[test]
    fn single_authenticated_workspace_only() {
        let mut c = json!({"version":1,"identity":{"userId":"u","isAuthenticated":true}});
        let mut p = json!({r#"["a","u",null]"#:{}});
        assert!(identity(1, &c, &p).is_ok());
        p[r#"["b","u",null]"#] = json!({});
        assert!(identity(1, &c, &p).is_err());
        c["identity"]["isAuthenticated"] = json!(false);
        assert!(identity(1, &c, &p).is_err());
    }
    #[test]
    fn receipt_is_not_a_text_match() {
        let r = json!({"queuedSubmission":{"id":"item","clientUserMessageId":"c","input":[{"type":"text","text":"same"}]}});
        assert!(receipt(&r, "c", "same"));
        assert!(!receipt(&r, "d", "same"));
        assert!(!receipt(&r, "c", "different"));
    }
}
