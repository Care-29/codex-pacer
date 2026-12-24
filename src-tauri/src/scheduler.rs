//! Pure M2 planner. Never drives Codex or creates reservations on its own.
//! Inputs belong to one validated snapshot; a caller must re-check before sending.
use crate::{Error, Result};
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Window {
    FiveHours,
    Week,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    At(i64),
    Reset {
        window: Window,
        cycle: u64,
        expected: i64,
    },
}
impl Trigger {
    pub fn after(created: i64, delay: u64) -> Result<Self> {
        let delay = i64::try_from(delay).map_err(|_| Error::Invalid)?;
        Ok(Self::At(created.checked_add(delay).ok_or(Error::Invalid)?))
    }
}
pub trait Clock {
    fn now_seconds(&self) -> i64;
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResetProof {
    Unknown,
    Same {
        window: Window,
        cycle: u64,
        expected: i64,
    },
    Advanced {
        window: Window,
        from: u64,
        at: i64,
    },
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Unverified,
    Idle,
    Busy,
    ActivityUnknown,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BusyPolicy {
    Wait,
    NativeQueue,
}
#[derive(serde::Serialize, Debug, PartialEq, Eq)]
pub enum Decision {
    NotDue,
    RefreshReset,
    ConfirmReset,
    ConfirmMissed,
    Paused,
    TargetUnverified,
    WaitForIdle,
    WaitForEarlier,
    WaitQuota,
    WaitGuard,
    WaitEnvironment,
    Reconcile,
    Eligible(i64),
}
#[derive(Clone, Copy)]
pub struct State {
    pub environment_ready: bool,
    pub manual_pause: bool,
    pub unresolved: bool,
    /// Only seconds when the environment was unavailable *after* due, not task age.
    /// None means the gap cannot be proved; a caller must compute from evidence.
    pub missed_seconds: Option<u64>,
    pub target: Target,
    pub native_queue_supported: bool,
    pub quota_available: Option<bool>,
    pub guard_allows: Option<bool>,
    pub reset: ResetProof,
}
pub fn evaluate(clock: &impl Clock, trigger: Trigger, policy: BusyPolicy, s: State) -> Decision {
    use Decision::*;
    let now = clock.now_seconds();
    if !s.environment_ready {
        return WaitEnvironment;
    }
    if s.unresolved {
        return Reconcile;
    }
    if s.manual_pause {
        return Paused;
    }
    let due = match trigger {
        Trigger::At(ts) => ts,
        Trigger::Reset {
            window,
            cycle,
            expected,
        } => match s.reset {
            ResetProof::Advanced {
                window: w,
                from,
                at,
            } if w == window && from == cycle && at <= now => at,
            ResetProof::Same {
                window: w,
                cycle: c,
                expected: actual,
            } if w == window && cycle == c => {
                return if now < actual { NotDue } else { RefreshReset }
            }
            ResetProof::Unknown if now < expected => return NotDue,
            _ => return ConfirmReset,
        },
    };
    if now < due {
        return NotDue;
    }
    if !s.missed_seconds.is_some_and(|n| n <= 3600) {
        return ConfirmMissed;
    }
    if s.target == Target::Unverified {
        return TargetUnverified;
    }
    if s.quota_available != Some(true) {
        return WaitQuota;
    }
    if s.guard_allows != Some(true) {
        return WaitGuard;
    }
    match policy {
        BusyPolicy::Wait if s.target != Target::Idle => WaitForIdle,
        BusyPolicy::NativeQueue if !s.native_queue_supported => WaitForIdle,
        _ => Eligible(due),
    }
}
/// Stable order for *one target*. A caller must still check the persistent claim.
pub fn ordered_candidates<T>(items: &mut [(i64, u64, T)]) {
    items.sort_by_key(|x| (x.0, x.1));
}
