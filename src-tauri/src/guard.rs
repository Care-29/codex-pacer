//! Pure local quota guard. Emits decisions only: never controls a Codex process.
//! A rule revision changes when its schedule or thresholds are edited.
use crate::scheduler::Window;
use crate::{Error, Result};
use std::collections::{HashMap, HashSet};
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum Action {
    Notify,
    Alert,
    Countdown,
    Stop,
}
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Level {
    pub window: Window,
    pub id: u32,
    pub threshold: f64,
    pub action: Action,
}
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Rule {
    pub revision: u64,
    pub days: u8,
    pub start: u16,
    pub end: u16,
    pub all_day: bool,
    pub levels: Vec<Level>,
}
pub struct Policy {
    rules: Vec<Rule>,
    minutes: Vec<Option<usize>>,
}
#[derive(serde::Serialize, Debug, PartialEq, Eq)]
pub struct Overlap {
    pub first: usize,
    pub second: usize,
    pub day: usize,
    pub start: usize,
    pub end: usize,
}
impl Policy {
    fn layout(rules: &[Rule]) -> Result<(Vec<Option<usize>>, Option<Overlap>)> {
        let mut minutes = vec![None; 7 * 1440];
        let mut revisions = HashSet::new();
        for (index, rule) in rules.iter().enumerate() {
            if !revisions.insert(rule.revision)
                || rule.days == 0
                || rule.days > 127
                || rule.start >= 1440
                || rule.end >= 1440
                || (!rule.all_day && rule.start == rule.end)
            {
                return Err(Error::Invalid);
            }
            let mut ids = HashSet::new();
            for l in &rule.levels {
                if !ids.insert((l.window, l.id))
                    || !l.threshold.is_finite()
                    || !(0.0..=100.0).contains(&l.threshold)
                {
                    return Err(Error::Invalid);
                }
            }
            let (start, span) = if rule.all_day {
                (0, 1440)
            } else {
                (
                    rule.start as usize,
                    (1440 + rule.end as usize - rule.start as usize) % 1440,
                )
            };
            for day in 0..7 {
                if rule.days & (1 << day) == 0 {
                    continue;
                }
                for i in 0..span {
                    let idx = (day * 1440 + start + i) % minutes.len();
                    if let Some(first) = minutes[idx] {
                        let start = idx % 1440;
                        let limit = (span - i).min(1440 - start);
                        let duration = (0..limit)
                            .take_while(|n| minutes[idx + *n] == Some(first))
                            .count();
                        return Ok((
                            vec![],
                            Some(Overlap {
                                first,
                                second: index,
                                day: idx / 1440,
                                start,
                                end: start + duration,
                            }),
                        ));
                    }
                    minutes[idx] = Some(index);
                }
            }
        }
        Ok((minutes, None))
    }
    pub fn overlap(rules: &[Rule]) -> Result<Option<Overlap>> {
        if rules.len() > 128 || rules.iter().any(|r| r.levels.len() > 64) {
            return Err(Error::Invalid);
        }
        Ok(Self::layout(rules)?.1)
    }
    pub fn new(rules: Vec<Rule>) -> Result<Self> {
        let (minutes, overlap) = Self::layout(&rules)?;
        if overlap.is_some() {
            return Err(Error::Conflict);
        }
        Ok(Self { rules, minutes })
    }
}
#[derive(Clone, Copy)]
pub struct Reading {
    pub cycle: u64,
    pub remaining: f64,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub rule: u64,
    pub window: Window,
    pub cycle: u64,
    pub threshold: u32,
}
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    StopNow,
    Allow,
    SnoozeUntil(i64),
    AllowWindow,
}
#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub current_rule: Option<u64>,
    pub blocking_keys: Vec<Key>,
    pub pause_new: bool,
    pub stopped: bool,
    pub stale: bool,
    pub exhausted: bool,
    pub active: Vec<Key>,
    pub notify: Vec<Key>,
    pub deadline: Option<i64>,
}
/// One instance per account binding. Never reuse across accounts.
#[derive(Default)]
pub struct Guard {
    responses: HashMap<Key, Response>,
    window_allows: HashSet<(Window, u64)>,
    announced: HashSet<Key>,
    pending: HashMap<Key, i64>,
    stopped: HashSet<Key>,
    active: HashSet<Key>,
}
impl Guard {
    /// Only respond to keys from the latest valid evaluation.
    pub fn respond(&mut self, key: Key, response: Response, now: i64) -> Result<()> {
        if !self.active.contains(&key) {
            return Err(Error::Stale);
        }
        if response == Response::StopNow {
            self.stopped.insert(key);
            self.pending.remove(&key);
            return Ok(());
        }
        if let Response::SnoozeUntil(t) = response {
            if t <= now {
                return Err(Error::Invalid);
            }
        }
        if response == Response::AllowWindow {
            self.window_allows.insert((key.window, key.cycle));
        } else {
            self.responses.insert(key, response);
        }
        self.pending.remove(&key);
        self.stopped.remove(&key);
        self.announced.remove(&key);
        self.active.remove(&key);
        Ok(())
    }
    /// Inputs are the *fresh* per-window readings, or None if missing/too old.
    /// minute_of_week is already localized (Monday 00:00=0) by the clock adapter.
    pub fn evaluate(
        &mut self,
        policy: &Policy,
        minute_of_week: usize,
        now: i64,
        five: Option<Reading>,
        week: Option<Reading>,
        work_or_request: bool,
        countdown_secs: u32,
    ) -> Outcome {
        let mut out = Outcome {
            current_rule: policy
                .minutes
                .get(minute_of_week)
                .and_then(|i| i.map(|idx| policy.rules[idx].revision)),
            blocking_keys: vec![],
            pause_new: false,
            stopped: false,
            stale: false,
            exhausted: false,
            active: vec![],
            notify: vec![],
            deadline: None,
        };
        let valid = |r: Option<Reading>| {
            r.filter(|x| x.remaining.is_finite() && (0.0..=100.0).contains(&x.remaining))
        };
        let (a, b) = match (valid(five), valid(week), policy.minutes.get(minute_of_week)) {
            (Some(a), Some(b), Some(_)) => (a, b),
            _ => {
                self.active.clear();
                self.pending.clear();
                self.announced.clear();
                out.pause_new = true;
                out.stale = true;
                return out;
            }
        };
        let same = |w: Window, c: u64| {
            if w == Window::FiveHours {
                a.cycle == c
            } else {
                b.cycle == c
            }
        };
        self.responses.retain(|k, r| {
            same(k.window, k.cycle) && !matches!(r,Response::SnoozeUntil(t) if *t<=now)
        });
        self.window_allows.retain(|(w, c)| same(*w, *c));
        out.exhausted = a.remaining <= 0.0 || b.remaining <= 0.0;
        out.pause_new = out.exhausted;
        let mut hits = vec![];
        if let Some(idx) = policy.minutes[minute_of_week] {
            let r = &policy.rules[idx];
            for level in &r.levels {
                let reading = if level.window == Window::FiveHours {
                    a
                } else {
                    b
                };
                let key = Key {
                    rule: r.revision,
                    window: level.window,
                    cycle: reading.cycle,
                    threshold: level.id,
                };
                if reading.remaining <= level.threshold
                    && !self.responses.contains_key(&key)
                    && !self.window_allows.contains(&(key.window, key.cycle))
                {
                    hits.push((key, level.action, level.threshold));
                }
            }
        }
        hits.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.2.total_cmp(&b.2))
                .then_with(|| a.0.threshold.cmp(&b.0.threshold))
        });
        self.active = hits.iter().map(|x| x.0).collect();
        self.pending.retain(|k, _| self.active.contains(k));
        self.stopped.retain(|k| self.active.contains(k));
        self.announced.retain(|k| self.active.contains(k));
        for (key, action, _) in hits {
            out.active.push(key);
            if action >= Action::Countdown {
                out.blocking_keys.push(key);
                out.pause_new = true;
            }
            if action == Action::Stop {
                self.stopped.insert(key);
            }
            if action == Action::Countdown && (work_or_request || self.pending.contains_key(&key)) {
                let end = *self
                    .pending
                    .entry(key)
                    .or_insert_with(|| now.saturating_add(countdown_secs.into()));
                if now >= end {
                    self.stopped.insert(key);
                } else {
                    out.deadline = Some(out.deadline.map_or(end, |v| v.min(end)));
                }
            }
            if work_or_request && self.announced.insert(key) {
                out.notify.push(key);
            }
        }
        out.stopped = !self.stopped.is_empty();
        if out.stopped {
            out.pause_new = true;
            out.deadline = None;
        }
        out
    }
}

use crate::{Epoch, Runtime};
use rusqlite::{params, OptionalExtension, TransactionBehavior};

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    epoch: Epoch,
    responses: Vec<(Key, Response)>,
    windows: Vec<(Window, u64)>,
    stopped: Vec<Key>,
    announced: Vec<Key>,
    pending: Vec<(Key, i64)>,
}
impl Guard {
    fn save(&self, e: &Epoch) -> Result<String> {
        serde_json::to_string(&Saved {
            epoch: e.clone(),
            responses: self.responses.iter().map(|(k, r)| (*k, *r)).collect(),
            windows: self.window_allows.iter().copied().collect(),
            stopped: self.stopped.iter().copied().collect(),
            announced: self.announced.iter().copied().collect(),
            pending: self.pending.iter().map(|(k, v)| (*k, *v)).collect(),
        })
        .map_err(|_| Error::Storage)
    }
    fn restore(s: Option<&str>, e: &Epoch) -> Result<Self> {
        let Some(s) = s else {
            return Ok(Self::default());
        };
        let saved: Saved = serde_json::from_str(s).map_err(|_| Error::Storage)?;
        let same = saved.epoch == *e;
        Ok(Self {
            responses: saved.responses.into_iter().collect(),
            window_allows: saved.windows.into_iter().collect(),
            stopped: saved.stopped.into_iter().collect(),
            announced: if same {
                saved.announced.into_iter().collect()
            } else {
                HashSet::new()
            },
            pending: if same {
                saved.pending.into_iter().collect()
            } else {
                HashMap::new()
            },
            active: HashSet::new(),
        })
    }
}
#[derive(Clone, Copy)]
pub struct Observation {
    pub minute_of_week: usize,
    pub now: i64,
    pub five: Option<Reading>,
    pub week: Option<Reading>,
    pub work_or_request: bool,
    pub countdown_secs: u32,
}
impl Runtime {
    // Evaluate a native-work notification against current evidence without
    // consuming a queue reminder, starting a countdown or persisting a waiver.
    pub(crate) fn peek_guard(&self, e: &Epoch, o: Observation) -> Result<Outcome> {
        let k = self.authorize(e)?;
        let row: Option<(String, Option<String>)> = self
            .store
            .db
            .query_row(
                "SELECT rules,state FROM guard_settings WHERE account_key=?",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (rules, saved) = row.unwrap_or(("[]".into(), None));
        let policy = Policy::new(serde_json::from_str(&rules).map_err(|_| Error::Storage)?)?;
        let mut temp = Guard::restore(saved.as_deref(), e)?;
        Ok(temp.evaluate(
            &policy,
            o.minute_of_week,
            o.now,
            o.five,
            o.week,
            o.work_or_request,
            o.countdown_secs,
        ))
    }
    pub fn guard_rules(&self, e: &Epoch) -> Result<(i64, Vec<Rule>)> {
        let k = self.authorize(e)?;
        let row: Option<(i64, String)> = self
            .store
            .db
            .query_row(
                "SELECT version,rules FROM guard_settings WHERE account_key=?",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match row {
            None => Ok((0, vec![])),
            Some((v, json)) => Ok((v, serde_json::from_str(&json).map_err(|_| Error::Storage)?)),
        }
    }
    /// Replacing a configuration intentionally revokes old per-threshold decisions.
    pub fn set_guard_rules(&mut self, e: &Epoch, expected: i64, rules: Vec<Rule>) -> Result<i64> {
        let k = self.authorize(e)?.to_owned();
        if rules.len() > 128 || rules.iter().any(|r| r.levels.len() > 64) {
            return Err(Error::Invalid);
        }
        let json = serde_json::to_string(&rules).map_err(|_| Error::Invalid)?;
        Policy::new(rules)?;
        let next = expected.checked_add(1).ok_or(Error::Invalid)?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let old: Option<i64> = tx
            .query_row(
                "SELECT version FROM guard_settings WHERE account_key=?",
                [&k],
                |r| r.get(0),
            )
            .optional()?;
        if old.unwrap_or(0) != expected {
            return Err(Error::Conflict);
        }
        tx.execute("INSERT INTO guard_settings(account_key,version,rules) VALUES(?,?,?) ON CONFLICT(account_key) DO UPDATE SET version=excluded.version,rules=excluded.rules,state=NULL",params![k,next,json])?;
        tx.commit()?;
        self.native.clear_prompt();
        Ok(next)
    }
    /// Re-evaluate a fresh, account-bound observation immediately before persisting
    /// any acknowledgement. An outdated UI version or inactive alert cannot waive a rule.
    pub fn guard_check(
        &mut self,
        e: &Epoch,
        o: Observation,
        reply: Option<(i64, Key, Response)>,
    ) -> Result<Outcome> {
        let k = self.authorize(e)?.to_owned();
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64, String, Option<String>)> = tx
            .query_row(
                "SELECT version,rules,state FROM guard_settings WHERE account_key=?",
                [&k],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let has_rule = row.is_some();
        let (v, rules, raw) = row.unwrap_or((0, "[]".into(), None));
        let p = Policy::new(serde_json::from_str(&rules).map_err(|_| Error::Storage)?)?;
        let mut g = Guard::restore(raw.as_deref(), e)?;
        let evaluate = |g: &mut Guard| {
            g.evaluate(
                &p,
                o.minute_of_week,
                o.now,
                o.five,
                o.week,
                o.work_or_request,
                o.countdown_secs,
            )
        };
        let mut result = evaluate(&mut g);
        if let Some((version, key, command)) = reply {
            if version != v {
                return Err(Error::Stale);
            }
            g.respond(key, command, o.now)?;
            result = evaluate(&mut g);
        }
        if has_rule {
            let data = g.save(e)?;
            tx.execute(
                "UPDATE guard_settings SET state=? WHERE account_key=?",
                params![data, k],
            )?;
        }
        tx.commit()?;
        Ok(result)
    }
}
