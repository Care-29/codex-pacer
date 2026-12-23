//! Pure local quota guard. Emits decisions only: never controls a Codex process.
//! A rule revision changes when its schedule or thresholds are edited.
use crate::scheduler::Window;
use crate::{Error, Result};
use std::collections::{HashMap, HashSet};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Notify,
    Alert,
    Countdown,
    Stop,
}
#[derive(Clone)]
pub struct Level {
    pub window: Window,
    pub id: u32,
    pub threshold: f64,
    pub action: Action,
}
#[derive(Clone)]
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
impl Policy {
    pub fn new(rules: Vec<Rule>) -> Result<Self> {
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
                    if minutes[idx].replace(index).is_some() {
                        return Err(Error::Conflict);
                    }
                }
            }
        }
        Ok(Self { rules, minutes })
    }
}
#[derive(Clone, Copy)]
pub struct Reading {
    pub cycle: u64,
    pub remaining: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub rule: u64,
    pub window: Window,
    pub cycle: u64,
    pub threshold: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    Allow,
    SnoozeUntil(i64),
    AllowWindow,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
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
            if (action < Action::Countdown || work_or_request) && self.announced.insert(key) {
                out.notify.push(key);
            }
        }
        out.stopped = !self.stopped.is_empty();
        if out.stopped {
            out.deadline = None;
        }
        out
    }
}
