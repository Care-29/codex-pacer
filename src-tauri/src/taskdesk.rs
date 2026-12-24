//! Full editor actions for the isolated fixture workspace. No transport lives here.
use crate::{
    fixture::{cycle, next},
    scheduler::Window,
    validate, Epoch, Error, Result, Runtime,
};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    Draft,
    Keep,
    After { seconds: u64 },
    At { at: i64 },
    Five,
    Week,
}
#[derive(Deserialize, Serialize)]
pub struct Editor {
    pub id: String,
    pub version: Option<i64>,
    pub target: String,
    pub body: String,
    pub when: When,
    pub queued: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Copy { new_id: String },
    RetryFailed,
    ResumeQuota,
    ConfirmMissed,
    Now,
    Received { attempt: String },
    NotReceived { attempt: String },
}
fn one(n: usize) -> Result<()> {
    if n == 1 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}
impl Runtime {
    pub fn save_fixture_task(&mut self, e: &Epoch, d: Editor, now: i64, fresh: bool) -> Result<()> {
        self.save_fixture_policy(e, d, now, fresh, None)
    }
    pub fn save_fixture_policy(
        &mut self,
        e: &Epoch,
        d: Editor,
        now: i64,
        fresh: bool,
        review: Option<bool>,
    ) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        if k != "fixture-only" {
            return Err(Error::NotReady);
        }
        validate(&d.id, 256)?;
        validate(&d.body, 1 << 20)?;
        if crate::directory::fixture_target(&d.target).is_none() || now < 0 {
            return Err(Error::Invalid);
        }
        let parts = match &d.when {
            When::Draft | When::Keep => None,
            When::At { at } if *at >= now => Some(("at", *at, None)),
            When::After { seconds } => Some((
                "relative",
                now.checked_add(i64::try_from(*seconds).map_err(|_| Error::Invalid)?)
                    .ok_or(Error::Invalid)?,
                None,
            )),
            When::Five | When::Week if fresh => {
                let (s, w) = if matches!(d.when, When::Five) {
                    ("five", Window::FiveHours)
                } else {
                    ("week", Window::Week)
                };
                Some((s, next(now, w), Some(cycle(now, w))))
            }
            _ => return Err(Error::Invalid),
        };
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(v) = d.version {
            one(tx.execute("UPDATE tasks SET body=?,target_id=?,version=version+1 WHERE account_key=? AND task_id=? AND version=?",params![d.body,d.target,k,d.id,v]).map_err(|_|Error::Conflict)?)?
        } else {
            one(tx
                .execute(
                    "INSERT INTO tasks(account_key,task_id,target_id,body) VALUES(?,?,?,?)",
                    params![k, d.id, d.target, d.body],
                )
                .map_err(|_| Error::Conflict)?)?;
        }
        if let Some(review) = review {
            tx.execute("INSERT INTO task_quota(account_key,task_id,review) VALUES(?,?,?) ON CONFLICT(account_key,task_id) DO UPDATE SET review=excluded.review",params![k,d.id,review])?;
        }
        if let Some((kind, due, cycle)) = parts {
            tx.execute("INSERT INTO plans(account_key,task_id,kind,due,cycle,enqueue) VALUES(?,?,?,?,?,?) ON CONFLICT(account_key,task_id) DO UPDATE SET kind=excluded.kind,due=excluded.due,cycle=excluded.cycle,enqueue=excluded.enqueue",params![k,d.id,kind,due,cycle,d.queued])?;
        } else if matches!(d.when, When::Keep) {
            one(tx.execute(
                "UPDATE plans SET enqueue=? WHERE account_key=? AND task_id=?",
                params![d.queued, k, d.id],
            )?)?;
        } else {
            tx.execute(
                "DELETE FROM plans WHERE account_key=? AND task_id=?",
                params![k, d.id],
            )?;
            tx.execute(
                "DELETE FROM fixture_failed WHERE account_key=? AND task_id=?",
                params![k, d.id],
            )?;
        }
        if !matches!(d.when, When::Keep) {
            tx.execute(
                "DELETE FROM fixture_gap WHERE account_key=? AND task_id=?",
                params![k, d.id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn fixture_action(
        &mut self,
        e: &Epoch,
        id: &str,
        v: i64,
        a: Action,
        now: i64,
    ) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        if k != "fixture-only" {
            return Err(Error::NotReady);
        }
        if matches!(a, Action::ResumeQuota)
            && !self
                .fresh_quota(e, now)?
                .is_some_and(|s| s.five.remaining > 0. && s.week.remaining > 0.)
        {
            return Err(Error::NotReady);
        }
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE account_key=? AND task_id=? AND version=?)",
            params![k, id, v],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(Error::Conflict);
        }
        let pending:Option<String>=tx.query_row("SELECT attempt_id FROM open_attempts WHERE account_key=? AND task_id=? AND task_version=?",params![k,id,v],|r|r.get(0)).optional()?;
        let failed: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM fixture_failed WHERE account_key=? AND task_id=?)",
            params![k, id],
            |r| r.get(0),
        )?;
        let retry = match a {
            Action::Received { attempt } | Action::NotReceived { attempt }
                if pending.as_ref() != Some(&attempt) =>
            {
                return Err(Error::Conflict)
            }
            Action::Received { attempt } => {
                one(tx.execute("DELETE FROM open_attempts WHERE attempt_id=?", [attempt])?)?;
                one(tx.execute(
                    "DELETE FROM tasks WHERE account_key=? AND task_id=? AND version=?",
                    params![k, id, v],
                )?)?;
                false
            }
            Action::NotReceived { attempt } => {
                let proof: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM fixture_evidence WHERE attempt_id=?)",
                    [&attempt],
                    |r| r.get(0),
                )?;
                if proof {
                    return Err(Error::Conflict);
                }
                one(tx.execute("DELETE FROM open_attempts WHERE attempt_id=?", [attempt])?)?;
                true
            }
            _ if pending.is_some() => return Err(Error::Conflict),
            Action::ResumeQuota if !failed => {
                one(tx.execute(
                    "UPDATE task_quota SET held=0 WHERE account_key=? AND task_id=? AND held=1",
                    params![k, id],
                )?)?;
                one(tx.execute("UPDATE tasks SET version=version+1 WHERE account_key=? AND task_id=? AND version=?",params![k,id,v])?)?;
                false
            }
            Action::Copy { new_id } => {
                validate(&new_id, 256)?;
                one(tx.execute("INSERT INTO tasks(account_key,task_id,target_id,body) SELECT account_key,?,target_id,body FROM tasks WHERE account_key=? AND task_id=? AND version=?",params![new_id,k,id,v]).map_err(|_|Error::Conflict)?)?;
                tx.execute("INSERT INTO task_quota(account_key,task_id,review) SELECT account_key,?,review FROM task_quota WHERE account_key=? AND task_id=?",params![new_id,k,id])?;
                false
            }
            Action::RetryFailed if failed => {
                one(tx.execute(
                    "DELETE FROM fixture_failed WHERE account_key=? AND task_id=?",
                    params![k, id],
                )?)?;
                true
            }
            Action::ConfirmMissed if !failed => {
                let secs: Option<i64> = tx
                    .query_row(
                        "SELECT seconds FROM fixture_gap WHERE account_key=? AND task_id=?",
                        params![k, id],
                        |r| r.get(0),
                    )
                    .optional()?;
                if !secs.is_some_and(|s| s > 3600) {
                    return Err(Error::Conflict);
                }
                true
            }
            Action::Now if !failed => {
                let overdue:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM fixture_gap WHERE account_key=? AND task_id=? AND seconds>3600)",params![k,id],|r|r.get(0))?;
                if overdue {
                    return Err(Error::Conflict);
                }
                true
            }
            _ => return Err(Error::Conflict),
        };
        if retry {
            // Keep queue/busy preference and manual pause. Guard and quota are rechecked by the worker.
            one(tx.execute(
                "UPDATE plans SET due=?,kind='at',cycle=NULL WHERE account_key=? AND task_id=?",
                params![now, k, id],
            )?)?;
            tx.execute(
                "DELETE FROM fixture_gap WHERE account_key=? AND task_id=?",
                params![k, id],
            )?;
            one(tx.execute("UPDATE tasks SET version=version+1 WHERE account_key=? AND task_id=? AND version=?",params![k,id,v])?)?;
        }
        tx.commit()?;
        Ok(())
    }
}
