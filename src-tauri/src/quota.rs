//! Host-independent quota refresh coordinator. No network, credential, CLI or
//! model-turn capability. Only a verified desktop adapter may complete a live read.
use crate::{
    fixture::Inputs,
    guard::{Observation, Reading},
    scheduler::{ResetProof, Window},
    Epoch, Error, Result, Runtime,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PERIOD: i64 = 60;
pub const TTL: i64 = 120;
const TIMEOUT: i64 = 12;
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Bucket {
    pub remaining: f64,
    pub reset: i64,
    pub cycle: Option<u64>,
    pub previous: Option<(u64, i64)>,
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Sample {
    pub at: i64,
    pub five: Bucket,
    pub week: Bucket,
}
impl Sample {
    fn valid(self, n: i64) -> bool {
        self.at >= 0
            && self.at <= n
            && n - self.at < TTL
            && [self.five, self.week].into_iter().all(|b| {
                b.remaining.is_finite()
                    && (0. ..=100.).contains(&b.remaining)
                    && b.reset > n
                    && b.reset < 10_000_000_000
                    && b.previous.is_none_or(|(old, at)| {
                        b.cycle.is_some_and(|c| c != old) && at >= 0 && at <= self.at
                    })
            })
    }
    pub fn window(self, w: Window) -> Bucket {
        match w {
            Window::FiveHours => self.five,
            Window::Week => self.week,
        }
    }
    pub fn proof(self, w: Window, c: u64) -> ResetProof {
        let b = self.window(w);
        if b.cycle == Some(c) {
            ResetProof::Same {
                window: w,
                cycle: c,
                expected: b.reset,
            }
        } else if let Some((from, at)) = b.previous.filter(|p| p.0 == c) {
            ResetProof::Advanced {
                window: w,
                from,
                at,
            }
        } else {
            ResetProof::Unknown
        }
    }
}
#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Reason {
    Timer,
    Event,
    Manual,
}
#[derive(Clone)]
pub struct Ticket {
    epoch: Epoch,
    id: u64,
    start: i64,
    manual: bool,
}
#[derive(Default)]
pub(crate) struct Refresh {
    last: Option<Sample>,
    accepted: bool,
    next: i64,
    retry: u8,
    seq: u64,
    pending: Option<Ticket>,
    manual: bool,
    latched: bool,
    source: Option<(bool, bool, u64, u64)>,
    event: bool,
    rate_account: Option<String>,
    clock: Option<i64>,
}
#[derive(Clone, Serialize)]
pub struct View {
    pub sampled_at: Option<i64>,
    pub usable: bool,
    pub manual_recovery: bool,
    pub needs_manual: bool,
    pub next_check: i64,
    pub five: Option<f64>,
    pub week: Option<f64>,
    pub five_reset: Option<i64>,
    pub week_reset: Option<i64>,
}
/// Optional additional evidence, supplied by a trusted desktop event/read path
/// that positively identifies these cycles. The observed percentage RPC alone
/// does not supply it. Never synthesize a witness from expected times.
#[derive(Copy, Clone)]
pub struct Witness {
    pub cycle: u64,
    pub advanced_from: Option<(u64, i64)>,
}
#[derive(Debug)]
pub enum Origin<'a> {
    Detached,
    VerifiedDesktop { rate_account_id: &'a str },
}
/// Wire shape established by the read-only preflight. Account scope must be
/// established independently by the trusted desktop connection, not by the UI.
/// ResetsAt/remaining are estimates, not cycle IDs or evidence of a rollover.
pub fn decode(origin: Origin<'_>, wire: &Value, at: i64) -> Result<Sample> {
    let Origin::VerifiedDesktop { rate_account_id } = origin else {
        return Err(Error::NotReady);
    };
    if rate_account_id.is_empty() || wire["accountId"].as_str() != Some(rate_account_id) {
        return Err(Error::Stale);
    }
    parse_windows(wire, at)
}

/// Display-only data has no cycles, binding, or path into the refresh coordinator.
#[derive(Serialize, Clone, Copy)]
pub struct Diagnostic {
    pub at: i64,
    pub five: f64,
    pub week: f64,
    pub five_reset: i64,
    pub week_reset: i64,
}

pub fn diagnostic(wire: &Value, at: i64) -> Result<Diagnostic> {
    let sample = parse_windows(wire, at)?;
    Ok(Diagnostic {
        at,
        five: sample.five.remaining,
        week: sample.week.remaining,
        five_reset: sample.five.reset,
        week_reset: sample.week.reset,
    })
}

fn parse_windows(wire: &Value, at: i64) -> Result<Sample> {
    let b = match wire.get("rateLimitsByLimitId") {
        Some(v) if !v.is_null() => v.get("codex"),
        _ => wire.get("rateLimits"),
    }
    .ok_or(Error::Invalid)?;
    if !b.is_object()
        || b.get("limitId")
            .is_some_and(|v| !v.is_null() && v.as_str() != Some("codex"))
    {
        return Err(Error::Invalid);
    }
    let mut five = None;
    let mut week = None;
    for v in [&b["primary"], &b["secondary"]] {
        let used = v["usedPercent"].as_f64().ok_or(Error::Invalid)?;
        let dest = match v["windowDurationMins"].as_u64() {
            Some(300) => &mut five,
            Some(10080) => &mut week,
            _ => return Err(Error::Invalid),
        };
        if dest.is_some() {
            return Err(Error::Invalid);
        }
        *dest = Some(Bucket {
            remaining: 100. - used,
            reset: v["resetsAt"].as_i64().ok_or(Error::Invalid)?,
            cycle: None,
            previous: None,
        });
    }
    let s = Sample {
        at,
        five: five.ok_or(Error::Invalid)?,
        week: week.ok_or(Error::Invalid)?,
    };
    if !s.valid(at) {
        return Err(Error::Invalid);
    }
    Ok(s)
}
impl Runtime {
    pub(crate) fn load_quota(&mut self, k: &str) -> Result<()> {
        let row: Option<(Option<String>, bool, bool)> = self
            .store
            .db
            .query_row(
                "SELECT summary,manual_recovery,latched FROM quota_state WHERE account_key=?",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let mut f = Refresh::default();
        if let Some((s, m, l)) = row {
            f.last = s.and_then(|v| serde_json::from_str(&v).ok());
            f.manual = m;
            f.latched = m && l;
        }
        self.refresh = f;
        Ok(())
    }
    fn store_quota(&self, e: &Epoch) -> Result<()> {
        let k = self.authorize(e)?;
        let f = &self.refresh;
        self.store.db.execute("INSERT INTO quota_state VALUES(?,?,?,?) ON CONFLICT(account_key) DO UPDATE SET summary=excluded.summary,manual_recovery=excluded.manual_recovery,latched=excluded.latched",
 params![k,f.last.and_then(|s|serde_json::to_string(&s).ok()),f.manual,f.latched])?;
        Ok(())
    }
    pub fn set_quota_recovery(&mut self, e: &Epoch, manual: bool) -> Result<()> {
        self.authorize(e)?;
        self.refresh.manual = manual;
        if manual && !self.refresh.accepted {
            self.refresh.latched = true;
        }
        if !manual {
            self.refresh.latched = false
        }
        self.store_quota(e)
    }
    /// Host-only, never exposed via IPC. Pin an independently verified rate account for this binding.
    pub fn pin_desktop_quota_source(&mut self, e: &Epoch, account: &str) -> Result<()> {
        self.authorize(e)?;
        crate::validate(account, 256)?;
        if self
            .refresh
            .rate_account
            .as_deref()
            .is_some_and(|id| id != account)
        {
            return Err(Error::Stale);
        }
        self.refresh.rate_account = Some(account.into());
        Ok(())
    }
    pub fn request_quota_event(&mut self) {
        self.refresh.accepted = false;
        self.refresh.pending = None;
        self.refresh.event = true;
    }
    pub fn begin_quota(&mut self, e: &Epoch, n: i64, why: Reason) -> Result<Option<Ticket>> {
        self.authorize(e)?;
        if n < 0 {
            return Err(Error::Invalid);
        }
        let f = &mut self.refresh;
        if let Some(t) = &f.pending {
            if n >= t.start && n - t.start < TIMEOUT {
                return Ok(None);
            }
            f.pending = None;
            f.accepted = false;
            f.latched |= f.manual;
        }
        let backwards = f
            .clock
            .or(f.last.map(|s| s.at))
            .is_some_and(|prev| n < prev);
        f.clock = Some(n);
        if f.manual
            && f.last
                .is_some_and(|s| n < s.at || n.saturating_sub(s.at) >= TTL)
        {
            f.latched = true;
        }
        if backwards {
            f.accepted = false;
        }
        if why == Reason::Timer && !f.event && !backwards && n < f.next {
            return Ok(None);
        }
        let t = Ticket {
            epoch: e.clone(),
            id: f.seq.checked_add(1).ok_or(Error::Invalid)?,
            start: n,
            manual: why == Reason::Manual,
        };
        f.event = false;
        f.seq = t.id;
        f.pending = Some(t.clone());
        Ok(Some(t))
    }
    fn finish_quota(&mut self, t: Ticket, n: i64, s: Option<Sample>) -> Result<()> {
        self.authorize(&t.epoch)?;
        let f = &mut self.refresh;
        if f.pending.as_ref().map(|p| p.id) != Some(t.id) {
            return Err(Error::Stale);
        }
        f.pending = None;
        let good =
            s.filter(|s| s.at >= t.start && s.valid(n) && n >= t.start && n - t.start < TIMEOUT);
        if let Some(s) = good {
            f.last = Some(s);
            f.accepted = true;
            f.retry = 0;
            f.next = n.saturating_add(PERIOD).min(s.five.reset).min(s.week.reset);
            if t.manual {
                f.latched = false
            }
        } else {
            f.accepted = false;
            f.latched |= f.manual;
            f.next = n.saturating_add(5i64 << f.retry.min(4));
            f.retry = (f.retry + 1).min(4);
        }
        if let Some(s) = good {
            if let Err(err) = self.update_expected(&t.epoch, s) {
                self.refresh.accepted = false;
                return Err(err);
            }
        }
        if let Err(e) = self.store_quota(&t.epoch) {
            self.refresh.accepted = false;
            return Err(e);
        }
        if good.is_none() {
            Err(Error::NotReady)
        } else {
            Ok(())
        }
    }
    pub fn complete_desktop_quota(
        &mut self,
        t: Ticket,
        n: i64,
        origin: Origin<'_>,
        wire: &Value,
    ) -> Result<()> {
        self.complete_desktop_quota_with_cycles(t, n, origin, wire, None)
    }
    pub fn complete_desktop_quota_with_cycles(
        &mut self,
        t: Ticket,
        n: i64,
        origin: Origin<'_>,
        wire: &Value,
        cycles: Option<(Witness, Witness)>,
    ) -> Result<()> {
        // Never promote two matching detached CLI samples to desktop authority.
        let pinned = matches!(&origin,Origin::VerifiedDesktop{rate_account_id} if Some(*rate_account_id)==self.refresh.rate_account.as_deref());
        let sample = if pinned {
            decode(origin, wire, n).ok()
        } else {
            None
        };
        let sample = sample.map(|mut s| {
            if let Some((a, b)) = cycles {
                for (bucket, w) in [(&mut s.five, a), (&mut s.week, b)] {
                    bucket.cycle = Some(w.cycle);
                    bucket.previous = w.advanced_from;
                }
            }
            s
        });
        self.finish_quota(t, n, sample)
    }
    fn update_expected(&mut self, e: &Epoch, s: Sample) -> Result<()> {
        let k = self.authorize(e)?.to_owned();
        let tx = self.store.db.transaction()?;
        for (kind, b) in [("five", s.five), ("week", s.week)] {
            let Some(c) = b.cycle.and_then(|v| i64::try_from(v).ok()) else {
                continue;
            };
            // Only adjust the *same positively identified* cycle, never roll an
            // unobserved one to the next. A reserved task version stays pinned.
            let mut st=tx.prepare("SELECT p.task_id FROM plans p WHERE p.account_key=? AND p.kind=? AND p.cycle=? AND p.due!=? AND NOT EXISTS(SELECT 1 FROM open_attempts o WHERE o.account_key=p.account_key AND o.task_id=p.task_id)")?;
            let ids = st
                .query_map(params![k, kind, c, b.reset], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(st);
            for id in ids {
                tx.execute(
                    "UPDATE tasks SET version=version+1 WHERE account_key=? AND task_id=?",
                    params![k, id],
                )?;
                tx.execute(
                    "UPDATE plans SET due=? WHERE account_key=? AND task_id=?",
                    params![b.reset, k, id],
                )?;
                tx.execute(
                    "DELETE FROM fixture_gap WHERE account_key=? AND task_id=?",
                    params![k, id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    pub fn quota_error(&mut self, t: Ticket, n: i64) -> Result<()> {
        self.finish_quota(t, n, None)
    }
    pub fn fresh_quota(&self, e: &Epoch, n: i64) -> Result<Option<Sample>> {
        self.authorize(e)?;
        let f = &self.refresh;
        Ok(f.last.filter(|s| f.accepted && !f.latched && s.valid(n)))
    }
    pub fn quota_view(&self, e: &Epoch, n: i64) -> Result<View> {
        let fresh = self.fresh_quota(e, n)?;
        let f = &self.refresh;
        Ok(View {
            sampled_at: f.last.map(|s| s.at),
            usable: fresh.is_some(),
            manual_recovery: f.manual,
            needs_manual: f.latched,
            next_check: f.next,
            five: fresh.map(|s| s.five.remaining),
            week: fresh.map(|s| s.week.remaining),
            five_reset: fresh.map(|s| s.five.reset),
            week_reset: fresh.map(|s| s.week.reset),
        })
    }
    pub fn quota_observation(
        &self,
        e: &Epoch,
        n: i64,
        m: usize,
        work: bool,
        countdown: u32,
    ) -> Result<Observation> {
        let s = self.fresh_quota(e, n)?;
        let r = |w| {
            s.and_then(|s| {
                let b = s.window(w);
                Some(Reading {
                    cycle: b.cycle?,
                    remaining: b.remaining,
                })
            })
        };
        Ok(Observation {
            now: n,
            minute_of_week: m,
            work_or_request: work,
            five: r(Window::FiveHours),
            week: r(Window::Week),
            countdown_secs: countdown,
        })
    }
    // Only this synthetic source has a known deterministic cycle and reset history.
    // Production decode above intentionally never fabricates source evidence.
    pub fn poll_fixture_quota(&mut self, e: &Epoch, n: i64, i: &Inputs, why: Reason) -> Result<()> {
        self.require_fixture(e)?;
        let sig = (i.online, i.fresh, i.five.to_bits(), i.week.to_bits());
        let changed = self.refresh.source != Some(sig);
        self.refresh.source = Some(sig);
        if !i.online && !changed && why != Reason::Manual {
            return Ok(());
        }
        let why = if changed && why == Reason::Timer {
            Reason::Event
        } else {
            why
        };
        if let Some(t) = self.begin_quota(e, n, why)? {
            let mk = |w, v| {
                let cycle = crate::fixture::cycle(n, w);
                Bucket {
                    remaining: v,
                    reset: crate::fixture::next(n, w),
                    cycle: Some(cycle),
                    previous: cycle
                        .checked_sub(1)
                        .map(|c| (c, (cycle as i64) * crate::fixture::span(w))),
                }
            };
            let s = (i.online && i.fresh).then(|| Sample {
                at: n,
                five: mk(Window::FiveHours, i.five),
                week: mk(Window::Week, i.week),
            });
            match self.finish_quota(t, n, s) {
                Ok(()) | Err(Error::NotReady) => (),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}
