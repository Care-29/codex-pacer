//! Local history for ordinary native-queue delivery. No transport or model-turn
//! inference lives here. A claim stays authoritative even when history expires.
use crate::{validate, Attempt, Epoch, Error, Result, Runtime};
use rusqlite::{named_params, params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const RETENTION: i64 = 90 * 24 * 60 * 60;
pub const PAGE: u32 = 50;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Checking,
    Reserved,
    Unknown,
    NotSent,
    Received,
    UserConfirmed,
    Cancelled,
}
impl Status {
    fn key(self) -> &'static str {
        match self {
            Self::Checking => "checking",
            Self::Reserved => "reserved",
            Self::Unknown => "unknown",
            Self::NotSent => "not_sent",
            Self::Received => "received",
            Self::UserConfirmed => "user_confirmed",
            Self::Cancelled => "cancelled",
        }
    }
    fn parse(s: &str) -> rusqlite::Result<Self> {
        match s {
            "checking" => Ok(Self::Checking),
            "reserved" => Ok(Self::Reserved),
            "unknown" => Ok(Self::Unknown),
            "not_sent" => Ok(Self::NotSent),
            "received" => Ok(Self::Received),
            "user_confirmed" => Ok(Self::UserConfirmed),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}

#[derive(Clone, Default)]
pub struct TargetInfo {
    pub title: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct Summary {
    pub id: String,
    pub version: i64,
    pub target: String,
    pub title: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub due: Option<i64>,
    pub updated_at: i64,
    pub status: Status,
    pub preview: String,
}
#[derive(Serialize, Debug)]
pub struct HistoryAttempt {
    pub id: String,
    pub version: i64,
    pub started_at: Option<i64>,
    pub reserved_at: Option<i64>,
    pub ended_at: Option<i64>,
    pub status: Status,
    pub reason: Option<String>,
    pub queue_id: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct Version {
    pub version: i64,
    pub target: String,
    pub title: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub due: Option<i64>,
    pub body: String,
}
#[derive(Serialize)]
pub struct HistoryPage<T> {
    pub items: Vec<T>,
    pub more: bool,
}
#[derive(Serialize)]
pub struct Detail {
    pub record: Summary,
    pub message: Version,
    pub attempts: HistoryPage<HistoryAttempt>,
}
fn page<T>(mut items: Vec<T>) -> HistoryPage<T> {
    let more = items.len() > PAGE as usize;
    items.truncate(PAGE as usize);
    HistoryPage { items, more }
}
fn one(changed: usize) -> Result<()> {
    if changed == 1 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}
fn safe_time(n: i64) -> Result<()> {
    if n >= 0 {
        Ok(())
    } else {
        Err(Error::Invalid)
    }
}
// Never store raw RPC errors or arbitrary text supplied as a failure reason.
fn safe_reason(s: &str) -> &'static str {
    match s {
        "read_timeout" => "read_timeout",
        "read_failed" => "read_failed",
        "queue_rpc_error" => "queue_rpc_error",
        "queue_receipt_mismatch" => "queue_receipt_mismatch",
        "network_error" => "network_error",
        "rate_limited" => "rate_limited",
        "service_unavailable" => "service_unavailable",
        "cli_unavailable" => "cli_unavailable",
        "in_progress" => "in_progress",
        "quota_unavailable" => "quota_unavailable",
        "quota" => "quota",
        "guard" => "guard",
        "target" => "target",
        "stale" => "stale",
        "changed" => "changed",
        "login" => "login",
        "workspace" => "workspace",
        "identity_unavailable" => "identity_unavailable",
        "desktop_changed" => "desktop_changed",
        "desktop_unavailable" => "desktop_unavailable",
        "desktop_index" => "desktop_index",
        "storage_error" => "storage_error",
        "unknown" => "unknown",
        "conflict" => "conflict",
        _ => "other",
    }
}
fn summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: row.get(0)?,
        version: row.get(1)?,
        target: row.get(2)?,
        title: row.get(3)?,
        project_id: row.get(4)?,
        project_name: row.get(5)?,
        due: row.get(6)?,
        updated_at: row.get(7)?,
        status: Status::parse(&row.get::<_, String>(8)?)?,
        preview: row
            .get::<_, String>(9)?
            .lines()
            .next()
            .unwrap_or("")
            .to_owned(),
    })
}
const SUMMARY: &str = "SELECT h.task_id,h.latest_version,v.target_id,v.title,v.project_id,v.project_name,v.due,h.updated_at,h.status,substr(v.body,1,80)
FROM dispatch_history h JOIN dispatch_versions v ON v.account_key=h.account_key AND v.task_id=h.task_id AND v.version=h.latest_version";
fn snapshot_version(
    db: &Connection,
    k: &str,
    id: &str,
    version: i64,
    info: &TargetInfo,
    now: i64,
    status: Status,
) -> Result<()> {
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM tasks WHERE account_key=? AND task_id=? AND version=?)",
        params![k, id, version],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(Error::Conflict);
    }
    db.execute("INSERT INTO dispatch_history(account_key,task_id,latest_version,updated_at,status) VALUES(?,?,?,?,?)
        ON CONFLICT(account_key,task_id) DO UPDATE SET latest_version=excluded.latest_version,updated_at=excluded.updated_at,status=excluded.status",
        params![k,id,version,now,status.key()])?;
    db.execute("INSERT INTO dispatch_versions(account_key,task_id,version,target_id,title,project_id,project_name,due,body)
        SELECT t.account_key,t.task_id,t.version,t.target_id,?4,?5,?6,p.due,t.body FROM tasks t LEFT JOIN plans p USING(account_key,task_id)
        WHERE t.account_key=?1 AND t.task_id=?2 AND t.version=?3
        ON CONFLICT(account_key,task_id,version) DO UPDATE SET title=COALESCE(excluded.title,dispatch_versions.title),project_id=COALESCE(excluded.project_id,dispatch_versions.project_id),project_name=COALESCE(excluded.project_name,dispatch_versions.project_name)",
        params![k,id,version,info.title,info.project_id,info.project_name])?;
    Ok(())
}
fn update_summary(
    db: &Connection,
    k: &str,
    id: &str,
    version: i64,
    now: i64,
    status: Status,
) -> Result<()> {
    one(db.execute("UPDATE dispatch_history SET updated_at=?,status=? WHERE account_key=? AND task_id=? AND latest_version=?",
        params![now,status.key(),k,id,version])?)
}
impl Runtime {
    // This maintenance entry is not exposed over IPC. No rows or counts from
    // other partitions are returned, and neither tasks nor locks cascade here.
    pub fn prune_dispatch_history(&self, now: i64) -> Result<()> {
        safe_time(now)?;
        self.store.db.execute(
            "DELETE FROM dispatch_history WHERE updated_at<=?",
            [now.saturating_sub(RETENTION)],
        )?;
        Ok(())
    }

    // Binding/restart recovery is never proof of receipt. A pre-check without a
    // claim is safe to check again; an already committed claim stays unresolved.
    pub fn recover_dispatch_history(&mut self, e: &Epoch, now: i64) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        safe_time(now)?;
        self.prune_dispatch_history(now)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("UPDATE dispatch_history SET updated_at=?2,status=CASE WHEN EXISTS(
            SELECT 1 FROM dispatch_attempts a WHERE a.account_key=dispatch_history.account_key AND a.task_id=dispatch_history.task_id AND a.status='reserved'
        ) THEN 'unknown' ELSE 'not_sent' END WHERE account_key=?1 AND EXISTS(
            SELECT 1 FROM dispatch_attempts a WHERE a.account_key=dispatch_history.account_key AND a.task_id=dispatch_history.task_id AND a.status IN ('checking','reserved'))",params![k,now])?;
        tx.execute("UPDATE dispatch_attempts SET ended_at=?2,status=CASE status WHEN 'reserved' THEN 'unknown' ELSE 'not_sent' END,
            reason=CASE status WHEN 'reserved' THEN 'receipt_not_recorded' ELSE 'check_interrupted' END WHERE account_key=?1 AND status IN ('checking','reserved')",params![k,now])?;
        tx.commit()?;
        Ok(())
    }
    pub fn begin_dispatch(
        &mut self,
        e: &Epoch,
        id: &str,
        version: i64,
        info: &TargetInfo,
        now: i64,
    ) -> Result<Attempt> {
        let k = self.authorize(e)?.to_owned();
        safe_time(now)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let target: String = tx
            .query_row(
                "SELECT target_id FROM tasks WHERE account_key=? AND task_id=? AND version=?",
                params![k, id, version],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Conflict)?;
        let blocked: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM open_attempts WHERE account_key=?1 AND target_id=?2)
            OR EXISTS(SELECT 1 FROM dispatch_attempts WHERE account_key=?1 AND task_id=?3 AND status IN ('checking','reserved'))",params![k,target,id],|r|r.get(0))?;
        if blocked {
            return Err(Error::Conflict);
        }
        snapshot_version(&tx, &k, id, version, info, now, Status::Checking)?;
        let attempt = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO dispatch_attempts(account_key,task_id,version,attempt_id,started_at,status) VALUES(?,?,?,?,?,'checking')",params![k,id,version,attempt,now])?;
        tx.commit()?;
        Ok(Attempt {
            task: id.into(),
            target,
            version,
            id: attempt,
        })
    }
    // History and the canonical claim are one durable commit, before any body
    // enters the transport. A crash after this point cannot authorize a replay.
    pub fn reserve_dispatch(&mut self, e: &Epoch, a: &Attempt, now: i64) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        safe_time(now)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        one(tx.execute("UPDATE dispatch_attempts SET status='reserved',reserved_at=? WHERE account_key=? AND task_id=? AND version=? AND attempt_id=? AND status='checking'",
            params![now,k,a.task,a.version,a.id])?)?;
        one(tx.execute(include_str!("../sql/claim_attempt.sql"),named_params!{":account_key":k,":task_id":a.task,":target_id":a.target,":expected_version":a.version,":attempt_id":a.id})?)?;
        update_summary(&tx, &k, &a.task, a.version, now, Status::Unknown)?;
        tx.commit()?;
        Ok(())
    }
    pub fn dispatch_error(&mut self, e: &Epoch, a: &Attempt, why: &str, now: i64) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        safe_time(now)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: String = tx.query_row("SELECT a.status FROM dispatch_attempts a JOIN dispatch_versions v USING(account_key,task_id,version) WHERE a.account_key=? AND a.task_id=? AND a.version=? AND a.attempt_id=? AND v.target_id=?",
            params![k,a.task,a.version,a.id,a.target],|r|r.get(0)).optional()?.ok_or(Error::Conflict)?;
        let status = match Status::parse(&prior)? {
            Status::Checking => Status::NotSent,
            Status::Reserved => Status::Unknown,
            _ => return Ok(()), // terminal evidence cannot be overwritten by a late error
        };
        one(tx.execute("UPDATE dispatch_attempts SET ended_at=?,status=?,reason=? WHERE account_key=? AND task_id=? AND version=? AND attempt_id=?",
            params![now,status.key(),safe_reason(why),k,a.task,a.version,a.id])?)?;
        update_summary(&tx, &k, &a.task, a.version, now, status)?;
        tx.commit()?;
        Ok(())
    }
    pub fn dispatch_received(
        &mut self,
        e: &Epoch,
        a: &Attempt,
        queue_id: &str,
        now: i64,
    ) -> Result<()> {
        validate(queue_id, 1024)?;
        self.finish_dispatch(e, a, Some(queue_id), now)
    }
    pub fn dispatch_user_confirmed(&mut self, e: &Epoch, a: &Attempt, now: i64) -> Result<()> {
        self.finish_dispatch(e, a, None, now)
    }
    fn finish_dispatch(
        &mut self,
        e: &Epoch,
        a: &Attempt,
        queue_id: Option<&str>,
        now: i64,
    ) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        safe_time(now)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<(String,Option<String>,String)> = tx.query_row("SELECT a.status,a.queue_id,v.target_id FROM dispatch_attempts a JOIN dispatch_versions v USING(account_key,task_id,version)
            WHERE a.account_key=? AND a.task_id=? AND a.version=? AND a.attempt_id=?",params![k,a.task,a.version,a.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        let status = if queue_id.is_some() {
            Status::Received
        } else {
            Status::UserConfirmed
        };
        if let Some((s, q, target)) = prior {
            if target != a.target {
                return Err(Error::Conflict);
            }
            if s == status.key() && q.as_deref() == queue_id {
                return Ok(());
            }
            if !matches!(s.as_str(), "reserved" | "unknown") {
                return Err(Error::Conflict);
            }
        } else {
            // Older open_attempts or expired history: manual confirmation is
            // new evidence, not a reconstruction of the old attempt's time.
            if queue_id.is_some() {
                return Err(Error::Conflict);
            }
            snapshot_version(
                &tx,
                &k,
                &a.task,
                a.version,
                &TargetInfo::default(),
                now,
                Status::Unknown,
            )?;
            tx.execute("INSERT INTO dispatch_attempts(account_key,task_id,version,attempt_id,status) VALUES(?,?,?,?,'unknown')",params![k,a.task,a.version,a.id])?;
        }
        one(tx.execute("DELETE FROM open_attempts WHERE account_key=? AND task_id=? AND target_id=? AND task_version=? AND attempt_id=?",params![k,a.task,a.target,a.version,a.id])?)?;
        one(tx.execute("UPDATE dispatch_attempts SET ended_at=?,status=?,queue_id=? WHERE account_key=? AND task_id=? AND version=? AND attempt_id=?",params![now,status.key(),queue_id,k,a.task,a.version,a.id])?)?;
        update_summary(&tx, &k, &a.task, a.version, now, status)?;
        one(tx.execute(
            "DELETE FROM tasks WHERE account_key=? AND task_id=? AND target_id=? AND version=?",
            params![k, a.task, a.target, a.version],
        )?)?;
        tx.commit()?;
        Ok(())
    }
    pub fn cancel_dispatch(
        &mut self,
        e: &Epoch,
        id: &str,
        version: i64,
        info: &TargetInfo,
        now: i64,
    ) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        safe_time(now)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let blocked: bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM open_attempts WHERE account_key=?1 AND task_id=?2)
            OR EXISTS(SELECT 1 FROM dispatch_attempts WHERE account_key=?1 AND task_id=?2 AND status IN ('checking','reserved'))",params![k,id],|r|r.get(0))?;
        if blocked {
            return Err(Error::Conflict);
        }
        snapshot_version(&tx, &k, id, version, info, now, Status::Cancelled)?;
        tx.execute("INSERT INTO dispatch_attempts(account_key,task_id,version,attempt_id,ended_at,status) VALUES(?,?,?,?,?,'cancelled')",params![k,id,version,Uuid::new_v4().to_string(),now])?;
        one(tx.execute(
            "DELETE FROM tasks WHERE account_key=? AND task_id=? AND version=?",
            params![k, id, version],
        )?)?;
        tx.commit()?;
        Ok(())
    }
    pub fn dispatch_history(
        &self,
        e: &Epoch,
        filter: Option<Status>,
        offset: u32,
        now: i64,
    ) -> Result<HistoryPage<Summary>> {
        let k = self.authorize(e)?;
        self.prune_dispatch_history(now)?;
        let condition = match filter {
            Some(Status::Received) | Some(Status::UserConfirmed) => {
                " AND h.status IN ('received','user_confirmed')"
            }
            Some(Status::Checking) => " AND h.status='checking'",
            Some(Status::Unknown) | Some(Status::Reserved) => " AND h.status='unknown'",
            Some(Status::NotSent) => " AND h.status='not_sent'",
            Some(Status::Cancelled) => " AND h.status='cancelled'",
            None => "",
        };
        let mut st=self.store.db.prepare(&format!("{SUMMARY} WHERE h.account_key=?{condition} ORDER BY h.updated_at DESC,h.task_id LIMIT ? OFFSET ?"))?;
        let rows = st
            .query_map(params![k, PAGE + 1, offset], summary)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(page(rows))
    }
    pub fn dispatch_detail(
        &self,
        e: &Epoch,
        id: &str,
        version: Option<i64>,
        offset: u32,
        now: i64,
    ) -> Result<Detail> {
        let k = self.authorize(e)?;
        self.prune_dispatch_history(now)?;
        let record = self
            .store
            .db
            .query_row(
                &format!("{SUMMARY} WHERE h.account_key=? AND h.task_id=?"),
                params![k, id],
                summary,
            )
            .optional()?
            .ok_or(Error::Conflict)?;
        let version = version.unwrap_or(record.version);
        let message=self.store.db.query_row("SELECT version,target_id,title,project_id,project_name,due,body FROM dispatch_versions WHERE account_key=? AND task_id=? AND version=?",params![k,id,version],|r|Ok(Version{
            version:r.get(0)?,target:r.get(1)?,title:r.get(2)?,project_id:r.get(3)?,project_name:r.get(4)?,due:r.get(5)?,body:r.get(6)?,
        })).optional()?.ok_or(Error::Conflict)?;
        let mut st=self.store.db.prepare("SELECT attempt_id,version,started_at,reserved_at,ended_at,status,reason,queue_id FROM dispatch_attempts WHERE account_key=? AND task_id=? ORDER BY COALESCE(started_at,ended_at) DESC,attempt_id LIMIT ? OFFSET ?")?;
        let rows = st
            .query_map(params![k, id, PAGE + 1, offset], |r| {
                Ok(HistoryAttempt {
                    id: r.get(0)?,
                    version: r.get(1)?,
                    started_at: r.get(2)?,
                    reserved_at: r.get(3)?,
                    ended_at: r.get(4)?,
                    status: Status::parse(&r.get::<_, String>(5)?)?,
                    reason: r.get(6)?,
                    queue_id: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Detail {
            record,
            message,
            attempts: page(rows),
        })
    }
}
