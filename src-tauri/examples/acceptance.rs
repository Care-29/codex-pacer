//! Transport-free half of the isolated queue acceptance test.
//! Uses synthetic partition/target aliases. The local driver must verify the real
//! binding, quota and exact test target before and after claiming. No UI command.
use codex_pacer_core::{
    guard::{Action, Level, Observation, Reading, Rule},
    plans::Deadline,
    scheduler::{Clock, ResetProof, State, Target, Window},
    Epoch, Error, Result, Runtime, Store,
};
use serde::Deserialize;
use std::{
    io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

struct Time(i64);
impl Clock for Time {
    fn now_seconds(&self) -> i64 {
        self.0
    }
}
fn time() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Invalid)?
        .as_secs() as i64)
}
fn bind(path: &Path) -> Result<(Runtime, Epoch)> {
    let mut r = Runtime::new(Store::open_private(path)?);
    let probe = r.observe_desktop(true);
    let e = r.confirm_identity(&probe, "isolated-acceptance")?;
    r.finish_sync(&e)?;
    Ok((r, e))
}
#[derive(Deserialize)]
#[serde(tag = "op")]
enum Request {
    Claim {
        five: f64,
        week: f64,
        sampled: i64,
        expires: i64,
        delay: u64,
    },
    Acknowledge {
        client: String,
    },
}
fn main() -> Result<()> {
    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|_| Error::Invalid)?;
    let request: Request = serde_json::from_str(&input).map_err(|_| Error::Invalid)?;
    let answer = execute(Path::new("pacer-acceptance-store"), request)?;
    println!("{answer}");
    Ok(())
}

fn execute(dir: &Path, request: Request) -> Result<String> {
    let (mut r, e) = bind(dir)?;
    match request {
        Request::Claim {
            five,
            week,
            sampled,
            expires,
            delay,
        } => {
            if !(1..=10).contains(&delay) || !r.snapshot()?.tasks.is_empty() {
                return Err(Error::Conflict);
            }
            let now = time()?;
            r.create(&e, "probe", "isolated", "synthetic acceptance")?;
            r.schedule(
                &e,
                "probe",
                1,
                Deadline::After { seconds: delay },
                true,
                &Time(now),
            )?;
            r.set_guard_rules(
                &e,
                0,
                vec![Rule {
                    revision: 1,
                    days: 127,
                    start: 0,
                    end: 0,
                    all_day: true,
                    levels: vec![
                        Level {
                            window: Window::Week,
                            id: 1,
                            threshold: 1.,
                            action: Action::Stop,
                        },
                        Level {
                            window: Window::FiveHours,
                            id: 2,
                            threshold: 1.,
                            action: Action::Stop,
                        },
                    ],
                }],
            )?;
            let state = |_: &codex_pacer_core::plans::Plan| State {
                environment_ready: true,
                manual_pause: false,
                unresolved: false,
                missed_seconds: Some(0),
                target: Target::ActivityUnknown,
                native_queue_supported: true,
                quota_available: Some(true),
                guard_allows: Some(true),
                reset: ResetProof::Unknown,
            };
            let quota = |n| Observation {
                minute_of_week: 0,
                now: n,
                countdown_secs: 30,
                work_or_request: true,
                // Ephemeral scope, no cycle-based waivers or reset triggers.
                five: Some(Reading {
                    cycle: 1,
                    remaining: five,
                }),
                week: Some(Reading {
                    cycle: 1,
                    remaining: week,
                }),
            };
            if r.reserve_next(&e, &Time(now), quota(now), state)?.is_some() {
                return Err(Error::Conflict);
            }
            std::thread::sleep(std::time::Duration::from_secs(delay));
            let n = time()?;
            if sampled > n || sampled < n - 30 || expires <= n {
                return Err(Error::Stale);
            }
            let a = r
                .reserve_next(&e, &Time(n), quota(n), state)?
                .ok_or(Error::NotReady)?;
            if a.task != "probe"
                || a.target != "isolated"
                || r.guard_check(&e, quota(n), None)?.pause_new
            {
                return Err(Error::Conflict);
            }
            // Only the private driver reads this synthetic attempt nonce.
            Ok(a.id)
        }
        Request::Acknowledge { client } => {
            let pending = r.snapshot()?.unresolved;
            if pending.len() != 1
                || pending[0].id != client
                || pending[0].task != "probe"
                || pending[0].target != "isolated"
            {
                return Err(Error::Conflict);
            }
            r.received(&e, &pending[0])?;
            let clean = r.snapshot()?;
            if !clean.tasks.is_empty() || !clean.unresolved.is_empty() {
                return Err(Error::Conflict);
            }
            Ok("cleared".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(week: f64, age: i64) -> Request {
        let n = time().unwrap();
        Request::Claim {
            five: 80.,
            week,
            sampled: n - age,
            expires: n + 60,
            delay: 1,
        }
    }

    #[test]
    fn stops_before_reservation_on_exhaustion_threshold_or_stale_sample() {
        for (week, age) in [(0., 0), (1., 0), (80., 31)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("private");
            let result = execute(&path, claim(week, age));
            if age > 30 {
                assert!(matches!(result, Err(Error::Stale)));
            } else {
                assert!(matches!(result, Err(Error::NotReady)));
            }
            let (mut r, _) = bind(&path).unwrap();
            let state = r.snapshot().unwrap();
            assert!(state.unresolved.is_empty());
            assert_eq!(state.tasks.len(), 1);
        }
    }

    #[test]
    fn reopen_requires_exact_ack_and_blocks_repeated_claim() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private");
        let client = execute(&path, claim(80., 0)).unwrap();
        assert!(matches!(
            execute(&path, claim(80., 0)),
            Err(Error::Conflict)
        ));
        assert!(matches!(
            execute(
                &path,
                Request::Acknowledge {
                    client: "wrong".into()
                }
            ),
            Err(Error::Conflict)
        ));
        assert_eq!(
            execute(&path, Request::Acknowledge { client }).unwrap(),
            "cleared"
        );
        let (r, e) = bind(&path).unwrap();
        assert!(r.plans(&e).unwrap().is_empty());
    }
}
