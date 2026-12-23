//! Opt-in, local-only transport. Has no CLI, HTTP, account or real Codex adapter.
use crate::{
    guard::{Observation, Outcome, Reading},
    plans::Plan,
    scheduler::{Clock, Decision, ResetProof, State, Target, Window},
    Attempt, Epoch, Error, Result, Runtime,
};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
#[derive(Serialize, Deserialize, Copy, Clone, Debug, PartialEq)]
pub enum Reply {
    Accepted,
    AcceptedStarted,
    AcceptedQueued,
    LostAck,
    Unknown,
    Rejected,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Inputs {
    pub online: bool,
    pub idle: bool,
    pub fresh: bool,
    pub five: f64,
    pub week: f64,
    pub reply: Reply,
    pub countdown: u32,
}
impl Default for Inputs {
    fn default() -> Self {
        Self {
            online: true,
            idle: true,
            fresh: true,
            five: 80.,
            week: 70.,
            reply: Reply::Accepted,
            countdown: 30,
        }
    }
}
impl Inputs {
    pub fn validate(&self) -> Result<()> {
        if !self.five.is_finite()
            || !self.week.is_finite()
            || !(0.0..=100.0).contains(&self.five)
            || !(0.0..=100.0).contains(&self.week)
            || !(1..=3600).contains(&self.countdown)
        {
            Err(Error::Invalid)
        } else {
            Ok(())
        }
    }
    pub fn quota(&self, now: i64, minute: usize, work: bool) -> Observation {
        let r = |remaining, w| {
            (self.online && self.fresh).then_some(Reading {
                remaining,
                cycle: cycle(now, w),
            })
        };
        Observation {
            now,
            minute_of_week: minute,
            work_or_request: work,
            five: r(self.five, Window::FiveHours),
            week: r(self.week, Window::Week),
            countdown_secs: self.countdown,
        }
    }
}
pub fn span(w: Window) -> i64 {
    if w == Window::FiveHours {
        18000
    } else {
        604800
    }
}
pub fn cycle(now: i64, w: Window) -> u64 {
    (now.max(0) / span(w)) as u64
}
pub fn next(now: i64, w: Window) -> i64 {
    now.max(0) - (now.max(0) % span(w)) + span(w)
}

pub struct At(pub i64);
impl Clock for At {
    fn now_seconds(&self) -> i64 {
        self.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Execution {
    Started,
    NotStarted,
    Unknown,
}
#[derive(Serialize, Clone)]
pub struct Receipt {
    pub id: String,
    pub execution: Execution,
}
#[derive(Serialize, Clone)]
pub struct Row {
    pub causes: Vec<&'static str>,
    pub blocking_keys: Vec<crate::guard::Key>,
    pub recovery_estimate: Option<i64>,
    pub id: String,
    pub state: String,
}
#[derive(Serialize, Clone)]
pub struct Report {
    pub affected_targets: usize,
    pub receipts: Vec<Receipt>,
    pub quota: crate::quota::View,
    pub now: i64,
    pub five_reset: i64,
    pub week_reset: i64,
    pub rows: Vec<Row>,
    pub guard: Outcome,
    pub submitted: Option<String>,
    pub delivered: Vec<String>,
}
impl Runtime {
    // Record only observed unavailable time after due. Runtime restart/clock jumps do not turn
    // a prolonged ordinary wait into a missed task. Conservative on backwards clock changes.
    fn gaps(&mut self, k: &str, now: i64, online: bool) -> Result<HashMap<String, u64>> {
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let last: Option<(i64, bool)> = tx
            .query_row(
                "SELECT last_at,online FROM fixture_clock WHERE account_key=?",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((last, was_online)) = last {
            if !online || !was_online || now.saturating_sub(last) > 3 || now < last {
                tx.execute("INSERT INTO fixture_gap(account_key,task_id,seconds) SELECT account_key,task_id, CASE WHEN ?1 < ?2 THEN 3601 ELSE min(3601,max(0,?1-max(?2,due))) END FROM plans WHERE account_key=?3 AND due<=max(?1,?2) AND paused=0 ON CONFLICT(account_key,task_id) DO UPDATE SET seconds=min(3601,seconds+excluded.seconds)",params![now,last,k])?;
            }
        }
        tx.execute("INSERT INTO fixture_clock VALUES(?,?,?) ON CONFLICT(account_key) DO UPDATE SET last_at=excluded.last_at,online=excluded.online",params![k,now,online])?;
        let out = {
            let mut q =
                tx.prepare("SELECT task_id,seconds FROM fixture_gap WHERE account_key=?")?;
            let v = q
                .query_map([k], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<HashMap<_, _>>>()?;
            v
        };
        tx.commit()?;
        Ok(out)
    }
    pub fn fixture_has_request(&self, e: &Epoch, now: i64) -> Result<bool> {
        self.require_fixture(e)?;
        Ok(self.store.db.query_row("SELECT EXISTS(SELECT 1 FROM plans p JOIN tasks t USING(account_key,task_id)
        WHERE p.account_key='fixture-only' AND p.paused=0 AND p.due<=?
        AND NOT EXISTS(SELECT 1 FROM task_quota q WHERE q.account_key=p.account_key AND q.task_id=p.task_id AND q.held=1)
        AND NOT EXISTS(SELECT 1 FROM fixture_failed f WHERE f.account_key=p.account_key AND f.task_id=p.task_id)
        AND NOT EXISTS(SELECT 1 FROM open_attempts a WHERE a.account_key=p.account_key AND a.target_id=t.target_id)
        AND NOT EXISTS(SELECT 1 FROM fixture_gap g WHERE g.account_key=p.account_key AND g.task_id=p.task_id AND g.seconds>3600))",[now],|r|r.get(0))?)
    }
    pub fn fixture_tick(
        &mut self,
        e: &Epoch,
        now: i64,
        minute: usize,
        i: &Inputs,
    ) -> Result<Report> {
        i.validate()?;
        if now < 0 || minute >= 10080 {
            return Err(Error::Invalid);
        }
        let key = self.authorize(e)?.to_owned();
        if key != "fixture-only" {
            return Err(Error::NotReady);
        }
        let gaps = self.gaps(&key, now, i.online)?;
        let mut delivered = vec![];
        let mut receipts = vec![];
        let mut affected = HashSet::new();
        let mut submitted = None;
        // Reopening Pacer or reconnecting can consume affirmative proof, never invoke submit again.
        if i.online {
            for a in self.snapshot()?.unresolved {
                let proof:Option<bool>=self.store.db.query_row("SELECT accepted FROM fixture_evidence WHERE attempt_id=? AND account_key=? AND task_id=? AND target_id=? AND version=?",params![a.id,key,a.task,a.target,a.version],|r|r.get(0)).optional()?;
                if let Some(accepted) = proof {
                    if accepted {
                        self.received(e, &a)?;
                        receipts.push(Receipt {
                            id: a.task.clone(),
                            execution: Execution::Unknown,
                        });
                        delivered.push(a.task)
                    } else {
                        self.fixture_reject(&key, &a)?;
                    }
                }
            }
        }
        let failed = {
            let mut q = self
                .store
                .db
                .prepare("SELECT task_id FROM fixture_failed WHERE account_key=?")?;
            let v = q
                .query_map([&key], |r| r.get(0))?
                .collect::<rusqlite::Result<HashSet<String>>>()?;
            v
        };
        let work = !i.idle || self.fixture_has_request(e, now)?;
        self.poll_fixture_quota(e, now, i, crate::quota::Reason::Timer)?;
        let sample = self.fresh_quota(e, now)?;
        let quota = self.quota_observation(e, now, minute, work, i.countdown)?;
        let guard = self.guard_check(e, quota, None)?;
        self.native.reconcile(&guard);
        let observe = |p: &Plan| {
            let w = if p.kind == "week" {
                Window::Week
            } else {
                Window::FiveHours
            };
            let reset = p
                .cycle
                .and_then(|c| sample.map(|s| s.proof(w, c)))
                .unwrap_or(ResetProof::Unknown);
            State {
                environment_ready: i.online,
                manual_pause: failed.contains(&p.id),
                unresolved: false,
                missed_seconds: Some(*gaps.get(&p.id).unwrap_or(&0)),
                target: if crate::directory::fixture_target(&p.target).is_none() {
                    Target::Unverified
                } else if i.idle {
                    Target::Idle
                } else {
                    Target::Busy
                },
                native_queue_supported: true,
                quota_available: Some(!guard.exhausted && !guard.stale),
                guard_allows: Some(!guard.pause_new),
                reset,
            }
        };
        let review = self.review(e, &At(now), observe)?;
        let mut rows = vec![];
        let mut took = false;
        let unresolved_targets = self
            .snapshot()?
            .unresolved
            .into_iter()
            .map(|a| a.target)
            .collect::<HashSet<_>>();
        let pending = self
            .snapshot()?
            .unresolved
            .into_iter()
            .map(|a| a.task)
            .collect::<HashSet<_>>();
        for (p, d) in review {
            if d == Decision::WaitQuota && guard.exhausted {
                self.store.db.execute("UPDATE task_quota SET held=1 WHERE account_key=? AND task_id=? AND review=1 AND held=0",params![key,p.id])?;
            }
            let held:bool=self.store.db.query_row("SELECT EXISTS(SELECT 1 FROM task_quota WHERE account_key=? AND task_id=? AND held=1)",params![key,p.id],|r|r.get(0))?;
            let mut label = if pending.contains(&p.id) {
                "Unknown".into()
            } else if held {
                "QuotaReview".into()
            } else if failed.contains(&p.id) {
                "Failed".into()
            } else {
                match d {
                    Decision::Eligible(_) => "Ready".into(),
                    _ => format!("{d:?}"),
                }
            };
            // Presentation retains independent conditions; it never feeds claims,
            // waivers, retries or interruption back into the scheduling decision.
            let mut causes = vec![];
            let mut estimate = None;
            if !i.online {
                causes.push("Offline");
            }
            if p.paused {
                causes.push("ManualPause");
            }
            if held {
                causes.push("QuotaReview");
            }
            if pending.contains(&p.id) {
                causes.push("UnknownReceipt")
            } else if unresolved_targets.contains(&p.target) {
                causes.push("TargetReceiptPending")
            }
            if failed.contains(&p.id) {
                causes.push("ExplicitRejection");
            }
            if crate::directory::fixture_target(&p.target).is_none() {
                causes.push("UnknownTarget");
            }
            if p.due <= now {
                if !i.idle && !p.queued && i.online {
                    causes.push("Busy");
                }
                if guard.stale {
                    causes.push("StaleQuota");
                }
                if let Some(s) = sample {
                    for (w, b) in [("FiveEmpty", s.five), ("WeekEmpty", s.week)] {
                        if b.remaining <= 0. {
                            causes.push(w);
                            estimate = Some(estimate.map_or(b.reset, |v: i64| v.max(b.reset)));
                        }
                    }
                }
                if !guard.blocking_keys.is_empty() {
                    causes.push("RuleGuard");
                }
                if d == Decision::ConfirmReset {
                    causes.push("ResetUnproven");
                }
                if gaps.get(&p.id).is_some_and(|n| *n > 3600) {
                    causes.push("Missed");
                }
                if d == Decision::WaitForEarlier {
                    causes.push("Earlier");
                }
            }
            let blocking_keys = if causes.contains(&"RuleGuard") {
                guard.blocking_keys.clone()
            } else {
                vec![]
            };
            if !blocking_keys.is_empty()
                && !p.paused
                && !held
                && !pending.contains(&p.id)
                && !unresolved_targets.contains(&p.target)
                && !failed.contains(&p.id)
                && !causes
                    .iter()
                    .any(|c| matches!(*c, "UnknownTarget" | "Missed" | "ResetUnproven" | "Offline"))
            {
                affected.insert(p.target.clone());
            }
            if !took && !held && matches!(d, Decision::Eligible(_)) && !guard.pause_new {
                // The synthetic transport is synchronous under the host's actor lock. Pin exact
                // task version before the only submit call. No external side effects or real target.
                let a = self.reserve(e, &p.id, &p.target, p.version)?;
                submitted = Some(p.id.clone());
                took = true;
                if i.reply != Reply::Unknown {
                    self.store.db.execute(
                        "INSERT INTO fixture_evidence VALUES(?,?,?,?,?,?)",
                        params![
                            a.id,
                            key,
                            a.task,
                            a.target,
                            a.version,
                            i.reply != Reply::Rejected
                        ],
                    )?;
                }
                match i.reply {
                    Reply::Accepted | Reply::AcceptedStarted | Reply::AcceptedQueued => {
                        let execution = match i.reply {
                            Reply::AcceptedStarted => Execution::Started,
                            Reply::AcceptedQueued => Execution::NotStarted,
                            _ => Execution::Unknown,
                        };
                        receipts.push(Receipt {
                            id: p.id.clone(),
                            execution,
                        });
                        self.received(e, &a)?;
                        delivered.push(p.id.clone());
                        label = "Delivered".into()
                    }
                    Reply::Rejected => {
                        self.fixture_reject(&key, &a)?;
                        causes.push("ExplicitRejection");
                        label = "Failed".into()
                    }
                    _ => {
                        causes.push("UnknownReceipt");
                        label = "Unknown".into()
                    }
                }
            }
            rows.push(Row {
                id: p.id,
                state: label,
                causes,
                blocking_keys,
                recovery_estimate: estimate,
            });
        }
        Ok(Report {
            affected_targets: affected.len(),
            receipts,
            now,
            quota: self.quota_view(e, now)?,
            five_reset: sample.map(|s| s.five.reset).unwrap_or(0),
            week_reset: sample.map(|s| s.week.reset).unwrap_or(0),
            rows,
            guard,
            submitted,
            delivered,
        })
    }
    fn fixture_reject(&mut self, k: &str, a: &Attempt) -> Result<()> {
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute("DELETE FROM open_attempts WHERE account_key=? AND task_id=? AND target_id=? AND task_version=? AND attempt_id=?",params![k,a.task,a.target,a.version,a.id])?!=1{return Err(Error::Conflict)}
        tx.execute("INSERT INTO fixture_failed VALUES(?,?)", params![k, a.task])?;
        tx.commit()?;
        Ok(())
    }
}

impl Runtime {
    pub fn require_fixture(&self, e: &Epoch) -> Result<()> {
        if self.authorize(e)? != "fixture-only" {
            Err(Error::NotReady)
        } else {
            Ok(())
        }
    }
    pub fn restore_fixture_config(&self, e: &Epoch) -> Result<Inputs> {
        self.require_fixture(e)?;
        let raw: Option<String> = self
            .store
            .db
            .query_row(
                "SELECT json FROM fixture_config WHERE account_key='fixture-only'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let config: Inputs = match raw {
            Some(raw) => serde_json::from_str(&raw).map_err(|_| Error::Storage)?,
            None => Inputs::default(),
        };
        config.validate()?;
        Ok(config)
    }
    pub fn save_fixture_config(&self, e: &Epoch, c: &Inputs) -> Result<()> {
        self.require_fixture(e)?;
        c.validate()?;
        self.store.db.execute("INSERT INTO fixture_config VALUES('fixture-only',?) ON CONFLICT(account_key) DO UPDATE SET json=excluded.json",[serde_json::to_string(c).map_err(|_|Error::Invalid)?])?;
        Ok(())
    }
}
