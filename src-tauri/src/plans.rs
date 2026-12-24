//! Persist immutable absolute deadlines. Old v1 drafts do not become runnable.
use crate::scheduler::{self, BusyPolicy, Clock, Decision, State, Trigger, Window};
use crate::{Attempt, Epoch, Error, Result, Runtime};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Deadline {
    At { at: i64 },
    After { seconds: u64 },
    Five { cycle: u64, expected: i64 },
    Week { cycle: u64, expected: i64 },
}
#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    pub id: String,
    pub target: String,
    pub version: i64,
    pub due: i64,
    pub kind: String,
    pub cycle: Option<u64>,
    pub queued: bool,
    pub paused: bool,
    pub order: i64,
}
impl Plan {
    fn trigger(&self) -> Result<Trigger> {
        match self.kind.as_str() {
            "at" | "relative" => Ok(Trigger::At(self.due)),
            "five" | "week" => Ok(Trigger::Reset {
                window: if self.kind == "five" {
                    Window::FiveHours
                } else {
                    Window::Week
                },
                cycle: self.cycle.ok_or(Error::Storage)?,
                expected: self.due,
            }),
            _ => Err(Error::Storage),
        }
    }
}
impl Runtime {
    /// Version changes and plan changes are atomic. A pinned attempt forbids both.
    pub fn schedule(
        &mut self,
        e: &Epoch,
        id: &str,
        v: i64,
        input: Deadline,
        queued: bool,
        clock: &impl Clock,
    ) -> Result<()> {
        let key = self.authorize(e)?.to_owned();
        let (kind, due, cycle) = match input {
            Deadline::At { at } if at >= 0 && at >= clock.now_seconds() => ("at", at, None),
            Deadline::At { .. } => return Err(Error::Invalid),
            Deadline::After { seconds } => (
                "relative",
                clock
                    .now_seconds()
                    .checked_add(i64::try_from(seconds).map_err(|_| Error::Invalid)?)
                    .ok_or(Error::Invalid)?,
                None,
            ),
            Deadline::Five { cycle, expected } => (
                "five",
                expected,
                Some(i64::try_from(cycle).map_err(|_| Error::Invalid)?),
            ),
            Deadline::Week { cycle, expected } => (
                "week",
                expected,
                Some(i64::try_from(cycle).map_err(|_| Error::Invalid)?),
            ),
        };
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        bump(&tx, &key, id, v)?;
        tx.execute("INSERT INTO plans(account_key,task_id,kind,due,cycle,enqueue) VALUES(?,?,?,?,?,?) ON CONFLICT(account_key,task_id) DO UPDATE SET kind=excluded.kind,due=excluded.due,cycle=excluded.cycle,enqueue=excluded.enqueue",params![key,id,kind,due,cycle,queued])?;
        tx.execute(
            "DELETE FROM fixture_gap WHERE account_key=? AND task_id=?",
            params![key, id],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn pause_plan(&mut self, e: &Epoch, id: &str, v: i64, paused: bool) -> Result<()> {
        self.pause_plan_inner(e, id, v, paused, None)
    }
    /// A manual pause/resume has an explicit local time. Persist its boundary
    /// with the task version, so an unobserved paused interval after a restart
    /// cannot consume the ordinary missed-send allowance.
    pub fn pause_plan_at(
        &mut self,
        e: &Epoch,
        id: &str,
        v: i64,
        paused: bool,
        now: i64,
    ) -> Result<()> {
        if now < 0 {
            return Err(Error::Invalid);
        }
        self.pause_plan_inner(e, id, v, paused, Some(now))
    }
    fn pause_plan_inner(
        &mut self,
        e: &Epoch,
        id: &str,
        v: i64,
        paused: bool,
        now: Option<i64>,
    ) -> Result<()> {
        let key = self.authorize(e)?.to_owned();
        let desktop_now = if key.starts_with("desktop/") {
            Some(now.ok_or(Error::Invalid)?)
        } else {
            None
        };
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(n) = desktop_now {
            let (was_paused, due): (bool, i64) = tx
                .query_row(
                    "SELECT paused,due FROM plans WHERE account_key=? AND task_id=?",
                    params![key, id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or(Error::Conflict)?;
            if was_paused != paused {
                let prior: Option<(i64, i64)> = tx
                    .query_row(
                        "SELECT checked,missed FROM desktop_wait WHERE account_key=? AND task_id=?",
                        params![key, id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let (checked, mut missed) = prior.unwrap_or((due, 0));
                if prior.is_some() && n < checked {
                    missed = 3601;
                } else if !was_paused
                    && n >= due
                    && (prior.is_none() || n.saturating_sub(checked) > 3)
                {
                    missed = missed
                        .saturating_add(n.saturating_sub(checked.max(due)))
                        .min(3601);
                }
                tx.execute("INSERT INTO desktop_wait(account_key,task_id,checked,missed) VALUES(?,?,?,?)
                    ON CONFLICT(account_key,task_id) DO UPDATE SET checked=excluded.checked,missed=excluded.missed",params![key,id,n,missed])?;
            }
        }
        bump(&tx, &key, id, v)?;
        if tx.execute(
            "UPDATE plans SET paused=? WHERE account_key=? AND task_id=?",
            params![paused, key, id],
        )? != 1
        {
            return Err(Error::Conflict);
        }
        tx.commit()?;
        Ok(())
    }
    pub fn plans(&self, e: &Epoch) -> Result<Vec<Plan>> {
        let key = self.authorize(e)?;
        let mut st=self.store.db.prepare("SELECT t.task_id,t.target_id,t.version,p.due,p.kind,p.cycle,p.enqueue,p.paused,p.seq FROM tasks t JOIN plans p USING(account_key,task_id) WHERE t.account_key=? ORDER BY p.due,p.seq")?;
        let rows = st.query_map([key], |r| {
            Ok(Plan {
                id: r.get(0)?,
                target: r.get(1)?,
                version: r.get(2)?,
                due: r.get(3)?,
                kind: r.get(4)?,
                cycle: r.get(5)?,
                queued: r.get(6)?,
                paused: r.get(7)?,
                order: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    /// The simulated adapter is consulted by ID, not display name. If it cannot
    /// establish the identity/target it returns Target::Unverified. Never sends.
    pub fn review(
        &self,
        e: &Epoch,
        clock: &impl Clock,
        mut observe: impl FnMut(&Plan) -> State,
    ) -> Result<Vec<(Plan, Decision)>> {
        let k = self.authorize(e)?;
        let plans = self.plans(e)?;
        let mut result = Vec::new();
        for p in plans {
            let mut state = observe(&p);
            state.manual_pause |= p.paused || self.store.db.query_row("SELECT EXISTS(SELECT 1 FROM task_quota WHERE account_key=? AND task_id=? AND held=1)",params![k,p.id],|r|r.get::<_,bool>(0))?;
            state.unresolved |= self.store.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM open_attempts WHERE account_key=? AND target_id=?)",
                params![k, p.target],
                |r| r.get::<_, bool>(0),
            )?;
            let d = scheduler::evaluate(
                clock,
                p.trigger()?,
                if p.queued {
                    BusyPolicy::NativeQueue
                } else {
                    BusyPolicy::Wait
                },
                state,
            );
            result.push((p, d));
        }
        result.sort_by_key(|(p, d)| {
            (
                match d {
                    Decision::Eligible(at) => *at,
                    _ => p.due,
                },
                p.order,
            )
        });
        // A later queued send may not jump over an older automatic wait on
        // the same target. Human-paused/manual-review tasks are not running
        // heads; an unresolved external attempt already pins its entire target.
        let mut heads = std::collections::HashSet::new();
        for (plan, decision) in &mut result {
            match decision {
                Decision::Eligible(_) => {
                    if !heads.insert(plan.target.clone()) {
                        *decision = Decision::WaitForEarlier;
                    }
                }
                Decision::WaitForIdle
                | Decision::WaitQuota
                | Decision::WaitGuard
                | Decision::RefreshReset
                    if plan.due <= clock.now_seconds() =>
                {
                    heads.insert(plan.target.clone());
                }
                _ => {}
            }
        }
        Ok(result)
    }
    /// Single caller serializes the coordinator. The durable claim is still checked
    /// with exact version and target if another connection has edited the plan.
    pub fn reserve_next(
        &mut self,
        e: &Epoch,
        clock: &impl Clock,
        quota: crate::guard::Observation,
        observe: impl FnMut(&Plan) -> State,
    ) -> Result<Option<Attempt>> {
        // Use the confirmed partition's guard decision, not a UI-supplied flag.
        // Unknown and hard-exhausted readings are also blocking without any rules.
        if self.guard_check(e, quota, None)?.pause_new {
            return Ok(None);
        }
        let candidates = self.review(e, clock, observe)?;
        for (p, d) in candidates {
            if matches!(d, Decision::Eligible(_)) {
                return self.reserve(e, &p.id, &p.target, p.version).map(Some);
            }
        }
        Ok(None)
    }
}
fn bump(tx: &rusqlite::Transaction<'_>, key: &str, id: &str, v: i64) -> Result<()> {
    match tx.execute(
        "UPDATE tasks SET version=version+1 WHERE account_key=? AND task_id=? AND version=?",
        params![key, id, v],
    ) {
        Ok(1) => Ok(()),
        Ok(_) => Err(Error::Conflict),
        Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) => {
            Err(Error::Conflict)
        }
        Err(_) => Err(Error::Storage),
    }
}
