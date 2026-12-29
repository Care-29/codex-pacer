use codex_pacer_core::guard::{Action, Level, Observation, Reading, Response, Rule};
use codex_pacer_core::plans::Deadline;
use codex_pacer_core::scheduler::*;
use codex_pacer_core::{Epoch, Error, Runtime, Store};
fn quota(now: i64) -> Observation {
    Observation {
        minute_of_week: 1,
        now,
        five: Some(Reading {
            cycle: 1,
            remaining: 90.,
        }),
        week: Some(Reading {
            cycle: 3,
            remaining: 90.,
        }),
        work_or_request: true,
        countdown_secs: 30,
    }
}
struct Time(i64);
impl Clock for Time {
    fn now_seconds(&self) -> i64 {
        self.0
    }
}
fn bind(r: &mut Runtime, k: &str) -> Epoch {
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, k).unwrap();
    r.finish_sync(&e).unwrap();
    e
}
fn idle() -> State {
    State {
        environment_ready: true,
        manual_pause: false,
        unresolved: false,
        missed_seconds: Some(0),
        target: Target::Idle,
        native_queue_supported: false,
        quota_available: Some(true),
        guard_allows: Some(true),
        reset: ResetProof::Unknown,
    }
}
#[test]
fn native_scheduler_reserves_only_due_tasks_then_reconciles() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "A");
    for id in ["t1", "t2"] {
        r.create(&e, id, "R", "fixture").unwrap();
        r.schedule(&e, id, 1, Deadline::After { seconds: 5 }, false, &Time(10))
            .unwrap();
    }
    assert!(r
        .reserve_next(&e, &Time(14), quota(14), |_| idle())
        .unwrap()
        .is_none());
    let a = r
        .reserve_next(&e, &Time(15), quota(15), |_| idle())
        .unwrap()
        .unwrap();
    assert_eq!(a.task, "t1");
    assert!(r
        .review(&e, &Time(16), |_| idle())
        .unwrap()
        .iter()
        .all(|(_, d)| *d == Decision::Reconcile));
    assert!(matches!(
        r.pause_plan(&e, "t1", 2, true),
        Err(Error::Conflict)
    ));
    r.received(&e, &a).unwrap();
    let next = r
        .reserve_next(&e, &Time(16), quota(16), |_| idle())
        .unwrap()
        .unwrap();
    assert_eq!(next.task, "t2");
}
#[test]
fn switch_exit_and_stale_versions_preserve_other_partition() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let a = bind(&mut r, "A");
    r.create(&a, "id", "R", "fixture").unwrap();
    r.schedule(&a, "id", 1, Deadline::At { at: 0 }, true, &Time(0))
        .unwrap();
    assert!(matches!(
        r.pause_plan(&a, "id", 1, true),
        Err(Error::Conflict)
    ));
    r.pause_plan(&a, "id", 2, true).unwrap();
    r.schedule(
        &a,
        "id",
        3,
        Deadline::Week {
            cycle: 2,
            expected: 5,
        },
        true,
        &Time(0),
    )
    .unwrap();
    let b = bind(&mut r, "B");
    assert!(r.plans(&b).unwrap().is_empty());
    assert!(matches!(r.plans(&a), Err(Error::Stale)));
    let a = bind(&mut r, "A");
    assert_eq!(
        r.review(&a, &Time(9000), |_| idle()).unwrap()[0].1,
        Decision::Paused
    );
    r.pause_plan(&a, "id", 4, false).unwrap();
    assert_eq!(
        r.review(&a, &Time(9000), |_| idle()).unwrap()[0].1,
        Decision::ConfirmReset
    );
}
#[test]
fn migration_of_v1_preserves_drafts_and_never_invents_due_dates() {
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;
    let temp = tempdir().unwrap();
    let path = temp.path().join("private");
    fs::create_dir(&path).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let file = path.join("tasks.sqlite3");
    let db = rusqlite::Connection::open(&file).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    db.execute_batch(include_str!("../sql/0001_tasks.sql"))
        .unwrap();
    db.execute("INSERT INTO tasks VALUES('A','id','R','fixture',1)", [])
        .unwrap();
    drop(db);
    let mut r = Runtime::new(Store::open_private(&path).unwrap());
    let e = bind(&mut r, "A");
    assert!(r.plans(&e).unwrap().is_empty());
    assert_eq!(r.body(&e, "id").unwrap(), "fixture");
    r.schedule(
        &e,
        "id",
        1,
        Deadline::After { seconds: 2 },
        false,
        &Time(10),
    )
    .unwrap();
    drop(r);
    let mut r = Runtime::new(Store::open_private(&path).unwrap());
    let e = bind(&mut r, "A");
    assert_eq!(r.plans(&e).unwrap()[0].due, 12);
}
#[test]
fn reserve_obeys_saved_guard_even_if_adapter_says_allow() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "A");
    r.create(&e, "one", "R", "fixture").unwrap();
    r.schedule(&e, "one", 1, Deadline::At { at: 0 }, false, &Time(0))
        .unwrap();
    let mut o = quota(121);
    o.five = None;
    assert!(r
        .reserve_next(&e, &Time(121), o, |_| idle())
        .unwrap()
        .is_none());
    let rule = Rule {
        revision: 3,
        days: 127,
        start: 0,
        end: 0,
        all_day: true,
        levels: vec![Level {
            window: Window::FiveHours,
            id: 7,
            threshold: 20.,
            action: Action::Stop,
        }],
    };
    let v = r.set_guard_rules(&e, 0, vec![rule]).unwrap();
    o.five = Some(Reading {
        cycle: 1,
        remaining: 18.,
    });
    assert!(r
        .reserve_next(&e, &Time(121), o, |_| idle())
        .unwrap()
        .is_none());
    let k = r.guard_check(&e, o, None).unwrap().active[0];
    r.guard_check(&e, o, Some((v, k, Response::Allow))).unwrap();
    o.five = Some(Reading {
        cycle: 1,
        remaining: 0.,
    });
    assert!(r
        .reserve_next(&e, &Time(121), o, |_| idle())
        .unwrap()
        .is_none());
    o.five = Some(Reading {
        cycle: 1,
        remaining: 8.,
    });
    assert_eq!(
        r.reserve_next(&e, &Time(121), o, |_| idle())
            .unwrap()
            .unwrap()
            .task,
        "one"
    );
}
