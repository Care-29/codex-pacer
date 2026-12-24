//! Window-independent actor. Only trusted lifecycle adapters drive binding changes;
//! the UI cannot supply a partition or transition this actor into Ready.
mod storage;
use serde::{Deserialize, Serialize};
pub use storage::{Attempt, Store, Task};
use uuid::Uuid;

#[derive(Debug)]
pub enum Error {
    Stale,
    NotReady,
    Conflict,
    Invalid,
    Storage,
    Incompatible,
}
pub type Result<T> = std::result::Result<T, Error>;
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Epoch(String);
impl Epoch {
    fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub enum Mode {
    Standby,
    Unbound,
    Syncing,
    Ready,
}
#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub mode: Mode,
    pub epoch: Epoch,
    pub tasks: Vec<Task>,
    pub unresolved: Vec<Attempt>,
}

pub struct Runtime {
    store: Store,
    refresh: quota::Refresh,
    native: native_work::Inbox,
    mode: Mode,
    epoch: Epoch,
    account: Option<String>,
}
impl Runtime {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            refresh: Default::default(),
            native: Default::default(),
            mode: Mode::Standby,
            epoch: Epoch::new(),
            account: None,
        }
    }
    /// Lifecycle boolean only; never exposes another partition's contents or count.
    pub fn has_unfinished(&self) -> Result<bool> {
        Ok(self
            .store
            .db
            .query_row("SELECT EXISTS (SELECT 1 FROM tasks)", [], |r| r.get(0))?)
    }
    fn reset(&mut self, mode: Mode) -> Epoch {
        self.refresh = Default::default();
        self.native = Default::default();
        self.mode = mode;
        self.account = None;
        self.epoch = Epoch::new();
        self.epoch.clone()
    }
    /// Authoritative lifecycle observation, not an asynchronous bridge reply.
    /// Rebind even when the account text matches; old instance callbacks must expire.
    pub fn observe_desktop(&mut self, running: bool) -> Epoch {
        self.reset(if running {
            Mode::Unbound
        } else {
            Mode::Standby
        })
    }
    pub fn confirm_identity(&mut self, probe: &Epoch, opaque_partition: &str) -> Result<Epoch> {
        self.check(probe)?;
        if self.mode != Mode::Unbound {
            return Err(Error::NotReady);
        }
        validate(opaque_partition, 256)?;
        let epoch = self.reset(Mode::Syncing);
        self.account = Some(opaque_partition.to_owned());
        Ok(epoch)
    }
    /// Called only after trusted initial bridge sync (not exposed via IPC).
    pub fn finish_sync(&mut self, token: &Epoch) -> Result<Snapshot> {
        self.check(token)?;
        if self.mode != Mode::Syncing {
            return Err(Error::NotReady);
        }
        let key = self.account.clone().ok_or(Error::NotReady)?;
        self.load_quota(&key)?;
        let (tasks, unresolved) = self.store.snapshot(&key)?;
        self.mode = Mode::Ready;
        Ok(Snapshot {
            mode: self.mode,
            epoch: self.epoch.clone(),
            tasks,
            unresolved,
        })
    }
    pub fn snapshot(&mut self) -> Result<Snapshot> {
        let (tasks, unresolved) = if self.mode == Mode::Ready {
            self.store
                .snapshot(self.account.as_deref().ok_or(Error::NotReady)?)?
        } else {
            (vec![], vec![])
        };
        Ok(Snapshot {
            mode: self.mode,
            epoch: self.epoch.clone(),
            tasks,
            unresolved,
        })
    }
    fn check(&self, token: &Epoch) -> Result<()> {
        if token != &self.epoch {
            Err(Error::Stale)
        } else {
            Ok(())
        }
    }
    fn authorize(&self, token: &Epoch) -> Result<&str> {
        self.check(token)?;
        if self.mode != Mode::Ready {
            return Err(Error::NotReady);
        }
        self.account.as_deref().ok_or(Error::NotReady)
    }
    pub fn create(&self, token: &Epoch, id: &str, target: &str, body: &str) -> Result<()> {
        let key = self.authorize(token)?;
        validate(id, 256)?;
        validate(target, 256)?;
        validate(body, 1 << 20)?;
        self.store.create(key, id, target, body)
    }
    pub fn edit(
        &self,
        token: &Epoch,
        id: &str,
        version: i64,
        target: &str,
        body: &str,
    ) -> Result<()> {
        let key = self.authorize(token)?;
        validate(id, 256)?;
        validate(target, 256)?;
        validate(body, 1 << 20)?;
        self.store.edit(key, id, version, target, body)
    }
    pub fn remove(&self, token: &Epoch, id: &str, version: i64) -> Result<()> {
        let key = self.authorize(token)?;
        // Ordinary-mode cancellation must append history transactionally;
        // no generic editor IPC can silently bypass that record.
        if key.starts_with("desktop/") {
            return Err(Error::NotReady);
        }
        self.store.remove(key, id, version)
    }
    pub fn body(&self, token: &Epoch, id: &str) -> Result<String> {
        self.store.body(self.authorize(token)?, id)
    }
    /// Persists a reservation only. No external sending capability exists here.
    pub fn reserve(&self, token: &Epoch, id: &str, target: &str, version: i64) -> Result<Attempt> {
        self.store
            .reserve(self.authorize(token)?, id, target, version)
    }
    /// Supply a backend-verified receipt's full tuple, never just text, from the
    /// current partition. Ambiguous receipts do not call this method.
    pub fn received(&mut self, token: &Epoch, evidence: &Attempt) -> Result<()> {
        let key = self.authorize(token)?.to_owned();
        self.store.received(&key, evidence)
    }
}
fn validate(s: &str, max: usize) -> Result<()> {
    if s.trim().is_empty() || s.len() > max || s.contains('\0') {
        Err(Error::Invalid)
    } else {
        Ok(())
    }
}

pub mod guard;
pub mod plans;
pub mod scheduler;

pub mod directory;
pub mod fixture;
pub mod native_work;
pub mod quota;

pub mod live;
pub mod taskdesk;

pub mod history;
