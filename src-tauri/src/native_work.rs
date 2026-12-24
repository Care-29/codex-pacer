//! A notification about a verified new native task is not a send request, and
//! cannot grant permission to submit, interrupt, or change guard responses.
use crate::{
    fixture::Inputs,
    guard::{Key, Outcome},
    Epoch, Error, Result, Runtime,
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
#[derive(Clone, Serialize)]
pub struct Prompt {
    pub last_event: u64,
    pub count: u32,
    pub target: String,
    #[serde(skip)]
    keys: Vec<Key>,
}
#[derive(Default)]
pub(crate) struct Inbox {
    cursor: u64,
    prompt: Option<Prompt>,
}
#[derive(Serialize, Clone)]
pub struct View {
    pub ask_again: bool,
    pub pending: Option<Prompt>,
}
#[derive(Serialize, Debug, PartialEq, Eq)]
pub enum ResultKind {
    Asked,
    Ignored,
    NotStopped,
    Duplicate,
    Unavailable,
}
impl Inbox {
    pub(crate) fn clear_prompt(&mut self) {
        self.prompt = None;
    }
    pub(crate) fn reconcile(&mut self, g: &Outcome) {
        if g.stale
            || !g.stopped
            || self
                .prompt
                .as_ref()
                .is_some_and(|p| !p.keys.iter().any(|k| g.blocking_keys.contains(k)))
        {
            self.prompt = None;
        }
    }
}
impl Runtime {
    pub fn native_view(&self, e: &Epoch) -> Result<View> {
        let k = self.authorize(e)?;
        let ask_again = self
            .store
            .db
            .query_row(
                "SELECT ask_again FROM native_work_pref WHERE account_key=?",
                [k],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(true);
        Ok(View {
            ask_again,
            pending: self.native.prompt.clone(),
        })
    }
    pub fn set_native_pref(&mut self, e: &Epoch, ask_again: bool) -> Result<()> {
        let k = self.authorize(e)?;
        self.store.db.execute("INSERT INTO native_work_pref VALUES(?,?) ON CONFLICT(account_key) DO UPDATE SET ask_again=excluded.ask_again",params![k,ask_again])?;
        if !ask_again {
            self.native.prompt = None;
        }
        Ok(())
    }
    pub fn next_fixture_event(&self, e: &Epoch) -> Result<u64> {
        self.require_fixture(e)?;
        self.native.cursor.checked_add(1).ok_or(Error::Invalid)
    }
    fn current_fixture_stop(&mut self, e: &Epoch, i: &Inputs, n: i64, m: usize) -> Result<Outcome> {
        self.require_fixture(e)?;
        self.poll_fixture_quota(e, n, i, crate::quota::Reason::Timer)?;
        let obs = self.quota_observation(e, n, m, false, i.countdown)?;
        self.peek_guard(e, obs)
    }
    /// Source sequence is monotonic for this binding. The only connected source
    /// is an explicit synthetic adapter; no bridge event, busy bit or window title
    /// is treated as evidence of a new user-started task.
    pub fn fixture_native_started(
        &mut self,
        e: &Epoch,
        seq: u64,
        target: &str,
        i: &Inputs,
        n: i64,
        m: usize,
    ) -> Result<ResultKind> {
        self.require_fixture(e)?;
        if crate::directory::fixture_target(target).is_none() || seq == 0 {
            return Err(Error::Invalid);
        }
        if seq <= self.native.cursor {
            return Ok(ResultKind::Duplicate);
        }
        let g = self.current_fixture_stop(e, i, n, m)?;
        self.native.cursor = seq;
        self.native.reconcile(&g);
        if g.stale || !i.online {
            return Ok(ResultKind::Unavailable);
        }
        if !g.stopped {
            return Ok(ResultKind::NotStopped);
        }
        if !self.native_view(e)?.ask_again {
            return Ok(ResultKind::Ignored);
        }
        let count = self
            .native
            .prompt
            .as_ref()
            .map_or(1, |p| p.count.saturating_add(1));
        self.native.prompt = Some(Prompt {
            last_event: seq,
            count,
            target: target.into(),
            keys: g.blocking_keys,
        });
        Ok(ResultKind::Asked)
    }
    /// Acknowledging the notice does not touch the queue, existing work or rules.
    pub fn acknowledge_native(
        &mut self,
        e: &Epoch,
        seq: u64,
        i: &Inputs,
        n: i64,
        m: usize,
    ) -> Result<()> {
        let g = self.current_fixture_stop(e, i, n, m)?;
        self.native.reconcile(&g);
        if self.native.prompt.as_ref().map(|p| p.last_event) != Some(seq) {
            return Err(Error::Stale);
        }
        self.native.prompt = None;
        Ok(())
    }
}
