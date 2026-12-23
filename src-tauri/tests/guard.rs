use codex_pacer_core::guard::*;
use codex_pacer_core::scheduler::Window::*;
fn rule() -> Rule {
    Rule {
        revision: 1,
        days: 127,
        start: 0,
        end: 0,
        all_day: true,
        levels: vec![
            Level {
                window: FiveHours,
                id: 1,
                threshold: 20.,
                action: Action::Countdown,
            },
            Level {
                window: FiveHours,
                id: 2,
                threshold: 10.,
                action: Action::Stop,
            },
            Level {
                window: Week,
                id: 3,
                threshold: 5.,
                action: Action::Stop,
            },
        ],
    }
}
fn rd(c: u64, n: f64) -> Option<Reading> {
    Some(Reading {
        cycle: c,
        remaining: n,
    })
}
fn sample(
    minute_of_week: usize,
    now: i64,
    five: Option<Reading>,
    week: Option<Reading>,
    work_or_request: bool,
) -> Observation {
    Observation {
        minute_of_week,
        now,
        five,
        week,
        work_or_request,
        countdown_secs: 30,
    }
}
#[test]
fn cross_midnight_overlap_and_adjacent_intervals() {
    let mut f = rule();
    f.days = 1 << 4;
    f.all_day = false;
    f.start = 22 * 60;
    f.end = 120;
    let mut s = f.clone();
    s.days = 1 << 5;
    s.revision = 2;
    s.start = 60;
    s.end = 180;
    assert!(Policy::new(vec![f.clone(), s.clone()]).is_err());
    s.start = 120;
    let p = Policy::new(vec![f, s]).unwrap();
    let mut g = Guard::default();
    let eval = |g: &mut Guard, n| g.evaluate(&p, sample(n, 0, rd(1, 9.), rd(3, 90.), true));
    assert_eq!(eval(&mut g, 5 * 1440 + 119).active[0].rule, 1);
    assert_eq!(eval(&mut g, 5 * 1440 + 120).active[0].rule, 2);
    assert!(!eval(&mut g, 5 * 1440 + 180).pause_new);
}
#[test]
fn no_work_prevents_countdown_until_request_and_no_repeat() {
    let p = Policy::new(vec![rule()]).unwrap();
    let mut g = Guard::default();
    let eval = |g: &mut Guard, t, w| g.evaluate(&p, sample(720, t, rd(1, 20.), rd(1, 90.), w));
    let idle = eval(&mut g, 0, false);
    assert!(idle.pause_new);
    assert!(idle.notify.is_empty());
    assert_eq!(idle.deadline, None);
    let r = eval(&mut g, 10, true);
    assert_eq!(r.deadline, Some(40));
    assert_eq!(r.notify.len(), 1);
    let r = eval(&mut g, 20, true);
    assert_eq!(r.deadline, Some(40));
    assert!(r.notify.is_empty());
    assert!(eval(&mut g, 40, false).stopped);
}
#[test]
fn threshold_release_never_waives_lower_or_other_window() {
    let p = Policy::new(vec![rule()]).unwrap();
    let mut g = Guard::default();
    let a = g.evaluate(&p, sample(0, 0, rd(1, 19.), rd(1, 90.), true));
    g.respond(a.active[0], Response::Allow, 0).unwrap();
    assert!(
        !g.evaluate(&p, sample(0, 1, rd(1, 19.), rd(1, 90.), true))
            .pause_new
    );
    let b = g.evaluate(&p, sample(0, 2, rd(1, 10.), rd(5, 4.), true));
    assert!(b.stopped);
    assert_eq!(b.active.len(), 2);
    let five = *b.active.iter().find(|k| k.window == FiveHours).unwrap();
    g.respond(five, Response::AllowWindow, 2).unwrap();
    let c = g.evaluate(&p, sample(0, 3, rd(2, 99.), rd(5, 4.), true));
    assert!(c.stopped);
    assert_eq!(c.active[0].window, Week);
}
#[test]
fn snooze_expires_and_stale_data_cancels_countdown() {
    let p = Policy::new(vec![rule()]).unwrap();
    let mut g = Guard::default();
    let a = g.evaluate(&p, sample(0, 0, rd(1, 20.), rd(1, 99.), true));
    g.respond(a.active[0], Response::SnoozeUntil(900), 0)
        .unwrap();
    assert!(
        !g.evaluate(&p, sample(0, 899, rd(1, 20.), rd(1, 99.), true))
            .pause_new
    );
    assert_eq!(
        g.evaluate(&p, sample(0, 900, rd(1, 20.), rd(1, 99.), true))
            .deadline,
        Some(930)
    );
    let x = g.evaluate(&p, sample(0, 929, None, rd(1, 99.), true));
    assert!(x.stale && x.pause_new && !x.stopped);
    assert!(g.respond(a.active[0], Response::Allow, 929).is_err());
    assert_eq!(
        g.evaluate(&p, sample(0, 931, rd(1, 20.), rd(1, 99.), true))
            .deadline,
        Some(961)
    );
}
#[test]
fn no_rules_still_respects_hard_exhaustion_and_bad_data() {
    let p = Policy::new(vec![]).unwrap();
    let mut g = Guard::default();
    assert!(
        g.evaluate(&p, sample(0, 0, rd(1, 0.), rd(2, 99.), false))
            .exhausted
    );
    assert!(
        g.evaluate(&p, sample(0, 0, rd(1, f64::NAN), rd(2, 99.), false))
            .stale
    );
    assert!(
        !g.evaluate(&p, sample(0, 0, rd(1, 0.001), rd(2, 99.), false))
            .pause_new
    );
}

#[test]
fn persisted_waivers_are_partitioned_versioned_and_cycle_limited() {
    use codex_pacer_core::{Error, Runtime, Store};
    use tempfile::tempdir;
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("pacer");
    let mk = || Runtime::new(Store::open_private(&path).unwrap());
    let bind = |r: &mut Runtime, k| {
        let p = r.observe_desktop(true);
        let e = r.confirm_identity(&p, k).unwrap();
        r.finish_sync(&e).unwrap();
        e
    };
    let mut r = mk();
    let e = bind(&mut r, "A");
    let v = r.set_guard_rules(&e, 0, vec![rule()]).unwrap();
    let mut o = Observation {
        minute_of_week: 1,
        now: 10,
        five: rd(1, 19.),
        week: rd(5, 80.),
        work_or_request: true,
        countdown_secs: 30,
    };
    let first = r.guard_check(&e, o, None).unwrap();
    assert_eq!(first.deadline, Some(40));
    let key = first.active[0];
    assert!(r
        .guard_check(&e, o, Some((v - 1, key, Response::Allow)))
        .is_err());
    assert!(
        !r.guard_check(&e, o, Some((v, key, Response::Allow)))
            .unwrap()
            .pause_new
    );
    drop(r);
    let mut r = mk();
    let b = bind(&mut r, "B");
    assert!(r.guard_rules(&b).unwrap().1.is_empty());
    let e = bind(&mut r, "A");
    assert!(!r.guard_check(&e, o, None).unwrap().pause_new);
    o.five = rd(2, 19.);
    assert!(r.guard_check(&e, o, None).unwrap().pause_new);
    assert!(matches!(
        r.set_guard_rules(&e, 0, vec![]),
        Err(Error::Conflict)
    ));
    o.five = rd(2, 0.);
    let out = r.guard_check(&e, o, None).unwrap();
    assert!(out.stopped && out.exhausted);
}
#[test]
fn previous_binding_countdown_must_not_fire_after_return() {
    use codex_pacer_core::{Runtime, Store};
    let mut r = Runtime::new(Store::memory().unwrap());
    let bind = |r: &mut Runtime| {
        let p = r.observe_desktop(true);
        let e = r.confirm_identity(&p, "A").unwrap();
        r.finish_sync(&e).unwrap();
        e
    };
    let a = bind(&mut r);
    r.set_guard_rules(&a, 0, vec![rule()]).unwrap();
    let mut o = Observation {
        minute_of_week: 1,
        now: 0,
        five: rd(1, 15.),
        week: rd(1, 99.),
        work_or_request: true,
        countdown_secs: 30,
    };
    assert_eq!(r.guard_check(&a, o, None).unwrap().deadline, Some(30));
    let b = bind(&mut r);
    o.now = 90;
    assert!(r.guard_check(&a, o, None).is_err());
    let x = r.guard_check(&b, o, None).unwrap();
    assert_eq!(x.deadline, Some(120));
    assert!(!x.stopped);
}
