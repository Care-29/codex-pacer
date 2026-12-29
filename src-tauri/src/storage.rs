use crate::{Error, Result};
use rusqlite::{named_params, params, Connection, TransactionBehavior};
use serde::Serialize;
use std::path::Path;
use uuid::Uuid;
const SCHEMA: &str = include_str!("../sql/0001_tasks.sql");
const CLAIM: &str = include_str!("../sql/claim_attempt.sql");
const RECOVER: &str = include_str!("../sql/recover_attempts.sql");
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Task {
    pub quota_review: bool,
    pub preview: String,
    pub id: String,
    pub target: String,
    pub version: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Attempt {
    pub task: String,
    pub target: String,
    pub version: i64,
    pub id: String,
}
pub struct Store {
    pub(super) db: Connection,
}
impl Store {
    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    /// Caller supplies a Pacer-owned file, never Codex's own store.
    #[cfg(unix)]
    pub fn open_private(dir: &Path) -> Result<Self> {
        use std::fs::{symlink_metadata, DirBuilder, OpenOptions};
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
        if !dir.exists() {
            DirBuilder::new()
                .mode(0o700)
                .create(dir)
                .or_else(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        Ok(())
                    } else {
                        Err(e)
                    }
                })
                .map_err(|_| Error::Storage)?;
        }
        let meta = symlink_metadata(dir).map_err(|_| Error::Storage)?;
        if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
            return Err(Error::Invalid);
        }
        let path = dir.join("tasks.sqlite3");
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(_) => return Err(Error::Storage),
        }
        let meta = symlink_metadata(&path).map_err(|_| Error::Storage)?;
        if !meta.is_file() || meta.nlink() != 1 || meta.permissions().mode() & 0o077 != 0 {
            return Err(Error::Invalid);
        }
        Self::init(Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?)
    }
    #[cfg(windows)]
    pub fn open_private(dir: &Path) -> Result<Self> {
        use std::fs::{self, OpenOptions};
        use std::os::windows::{
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawHandle,
        };
        use windows_sys::Win32::Storage::FileSystem::*;
        // The caller uses the current user's LocalAppData. Inherit its ACL.
        match fs::create_dir(dir) {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(Error::Storage),
            _ => {}
        }
        let meta = fs::symlink_metadata(dir).map_err(|_| Error::Storage)?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Error::Invalid);
        }
        let path = dir.join("tasks.sqlite3");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&path)
            .map_err(|_| Error::Storage)?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // Keep the handle open without delete sharing until SQLite has opened it.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
            || info.nNumberOfLinks != 1
            || info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)
                != 0
        {
            return Err(Error::Invalid);
        }
        let db = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        drop(file);
        Self::init(db)
    }
    fn init(mut db: Connection) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        // Serialize discovery and first migration. Keep using v1's canonical DDL.
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        match version {
            0 => {
                let n: i64 = tx.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )?;
                if n != 0 {
                    return Err(Error::Incompatible);
                }
                let ddl = SCHEMA
                    .split_once("BEGIN IMMEDIATE;")
                    .and_then(|(_, s)| s.rsplit_once("COMMIT;"))
                    .ok_or(Error::Incompatible)?
                    .0;
                tx.execute_batch(ddl)?;
            }
            1..=8 => {
                tx.prepare("SELECT account_key,task_id,target_id,version,body FROM tasks LIMIT 0")?;
                tx.prepare(RECOVER)?;
            }
            _ => return Err(Error::Incompatible),
        }
        if version < 2 {
            tx.execute_batch(include_str!("../sql/0002_plans.sql"))?;
        }
        tx.prepare("SELECT seq,kind,due,cycle,enqueue,paused FROM plans LIMIT 0")?;
        if version < 3 {
            tx.execute_batch(include_str!("../sql/0003_guard.sql"))?;
        }
        tx.prepare("SELECT version,rules,state FROM guard_settings LIMIT 0")?;
        if version < 4 {
            tx.execute_batch(include_str!("../sql/0004_fixture.sql"))?;
        }
        tx.prepare("SELECT last_at,online FROM fixture_clock LIMIT 0")?;
        if version < 5 {
            tx.execute_batch(include_str!("../sql/0005_fixture_config.sql"))?;
        }
        tx.prepare("SELECT json FROM fixture_config LIMIT 0")?;
        if version < 6 {
            tx.execute_batch(include_str!("../sql/0006_quota.sql"))?;
        }
        tx.prepare("SELECT summary,latched,manual_recovery FROM quota_state LIMIT 0")?;
        tx.prepare("SELECT review,held FROM task_quota LIMIT 0")?;
        if version < 7 {
            tx.execute_batch(include_str!("../sql/0007_native_pref.sql"))?;
        }
        tx.prepare("SELECT ask_again FROM native_work_pref LIMIT 0")?;
        // Additive desktop-only state. Existing tasks never imply ongoing consent.
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS desktop_queue_consent(
            account_key TEXT PRIMARY KEY NOT NULL
        ) WITHOUT ROWID;",
        )?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS desktop_wait(
           account_key TEXT NOT NULL, task_id TEXT NOT NULL, checked INTEGER NOT NULL, missed INTEGER NOT NULL,
           PRIMARY KEY(account_key,task_id), FOREIGN KEY(account_key,task_id) REFERENCES tasks ON DELETE CASCADE
        ) WITHOUT ROWID;")?;
        if version < 8 {
            tx.execute_batch(include_str!("../sql/0008_dispatch_history.sql"))?;
        }
        tx.prepare("SELECT updated_at,status FROM dispatch_history LIMIT 0")?;
        tx.prepare("SELECT version,body FROM dispatch_versions LIMIT 0")?;
        tx.prepare("SELECT status,queue_id FROM dispatch_attempts LIMIT 0")?;
        tx.commit()?;
        // Full history bodies are private and must not remain in freed SQLite pages.
        db.pragma_update(None, "secure_delete", "ON")?;
        Ok(Self { db })
    }
    pub(super) fn snapshot(&mut self, key: &str) -> Result<(Vec<Task>, Vec<Attempt>)> {
        let tx = self.db.transaction()?;
        let tasks = {
            let mut st = tx.prepare(
                "SELECT t.task_id,t.target_id,t.version,substr(t.body,1,80),COALESCE(q.review,0) FROM tasks t LEFT JOIN task_quota q USING(account_key,task_id) WHERE t.account_key=? ORDER BY t.task_id",
            )?;
            let rows = st.query_map([key], |r| {
                Ok(Task {
                    quota_review: r.get(4)?,
                    preview: r
                        .get::<_, String>(3)?
                        .lines()
                        .next()
                        .unwrap_or("")
                        .to_owned(),
                    id: r.get(0)?,
                    target: r.get(1)?,
                    version: r.get(2)?,
                })
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let attempts = {
            let mut st = tx.prepare(RECOVER)?;
            let rows = st.query_map([key], |r| {
                Ok(Attempt {
                    task: r.get(0)?,
                    target: r.get(1)?,
                    version: r.get(2)?,
                    id: r.get(3)?,
                })
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        tx.commit()?;
        Ok((tasks, attempts))
    }
    pub(super) fn create(&self, k: &str, id: &str, target: &str, body: &str) -> Result<()> {
        changed(self.db.execute(
            "INSERT INTO tasks(account_key,task_id,target_id,body) VALUES(?,?,?,?)",
            params![k, id, target, body],
        ))
    }
    pub(super) fn edit(&self, k: &str, id: &str, v: i64, target: &str, body: &str) -> Result<()> {
        changed(self.db.execute("UPDATE tasks SET target_id=?,body=?,version=version+1 WHERE account_key=? AND task_id=? AND version=?",params![target,body,k,id,v]))
    }
    pub(super) fn remove(&self, k: &str, id: &str, v: i64) -> Result<()> {
        changed(self.db.execute(
            "DELETE FROM tasks WHERE account_key=? AND task_id=? AND version=?",
            params![k, id, v],
        ))
    }
    pub(super) fn body(&self, k: &str, id: &str) -> Result<String> {
        use rusqlite::OptionalExtension;
        self.db
            .query_row(
                "SELECT body FROM tasks WHERE account_key=? AND task_id=?",
                params![k, id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Conflict)
    }
    pub(super) fn reserve(&self, k: &str, id: &str, target: &str, v: i64) -> Result<Attempt> {
        let aid = Uuid::new_v4().to_string();
        changed(self.db.execute(CLAIM,named_params!{":account_key":k,":task_id":id,":target_id":target,":expected_version":v,":attempt_id":&aid}))?;
        Ok(Attempt {
            task: id.to_owned(),
            target: target.to_owned(),
            version: v,
            id: aid,
        })
    }
    pub(super) fn received(&mut self, k: &str, a: &Attempt) -> Result<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        changed(tx.execute("DELETE FROM open_attempts WHERE account_key=? AND task_id=? AND target_id=? AND task_version=? AND attempt_id=?",params![k,a.task,a.target,a.version,a.id]))?;
        changed(tx.execute(
            "DELETE FROM tasks WHERE account_key=? AND task_id=? AND target_id=? AND version=?",
            params![k, a.task, a.target, a.version],
        ))?;
        tx.commit()?;
        Ok(())
    }
}
fn changed(r: rusqlite::Result<usize>) -> Result<()> {
    match r {
        Ok(1) => Ok(()),
        Ok(_) => Err(Error::Conflict),
        Err(ref e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) => {
            Err(Error::Conflict)
        }
        Err(_) => Err(Error::Storage),
    }
}
