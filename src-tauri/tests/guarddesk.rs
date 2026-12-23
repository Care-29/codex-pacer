use codex_pacer_core::{
    fixture::{Inputs, Reply},
    guard::{Action, Level, Response, Rule},
    scheduler::Window,
    taskdesk::{Editor, When},
    Epoch, Runtime, Store,
};
fn bind(s: Store) -> (Runtime, Epoch) {
    let mut r = Runtime::new(s);
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "fixture-only").unwrap();
    r.finish_sync(&e).unwrap();
    (r, e)
}
fn rule() -> Rule {
    Rule {
        revision: 99,
        days: 127,
        start: 0,
        end: 0,
        all_day: true,
        levels: vec![
            Level {
                window: Window::FiveHours,
                id: 1,
                threshold: 20.,
                action: Action::Countdown,
            },
            Level {
                window: Window::Week,
                id: 2,
                threshold: 20.,
                action: Action::Notify,
            },
        ],
    }
}
fn task(r: &mut Runtime, e: &Epoch) {
    r.save_fixture_task(
        e,
        Editor {
            id: "t".into(),
            version: None,
            body: "synthetic".into(),
            target: "演示对话-A".into(),
            when: When::At { at: 1 },
            queued: false,
        },
        1,
        true,
    )
    .unwrap();
}
#[test]
fn saved_fixture_keeps_disconnected_or_stale_on_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let (mut r, e) = bind(Store::open_private(&path).unwrap());
    let i = Inputs {
        online: false,
        five: 5.,
        fresh: false,
        reply: Reply::Unknown,
        ..Default::default()
    };
    r.save_fixture_config(&e, &i).unwrap();
    task(&mut r, &e);
    drop(r);
    let (mut r, e) = bind(Store::open_private(&path).unwrap());
    let i = r.restore_fixture_config(&e).unwrap();
    assert!(!i.online && !i.fresh);
    assert_eq!(i.reply, Reply::Unknown);
    assert!(r.fixture_tick(&e, 1, 0, &i).unwrap().submitted.is_none());
}
#[test]
fn background_countdown_stops_snoozing_one_window_does_not_waive_another() {
    let (mut r, e) = bind(Store::memory().unwrap());
    let v = r.set_guard_rules(&e, 0, vec![rule()]).unwrap();
    task(&mut r, &e);
    let i = Inputs {
        five: 10.,
        week: 5.,
        countdown: 2,
        ..Default::default()
    };
    let first = r.fixture_tick(&e, 1, 0, &i).unwrap();
    assert_eq!(first.guard.deadline, Some(3));
    assert_eq!(first.guard.notify.len(), 2);
    let five = first
        .guard
        .active
        .iter()
        .find(|k| k.window == Window::FiveHours)
        .copied()
        .unwrap();
    let week = first
        .guard
        .active
        .iter()
        .find(|k| k.window == Window::Week)
        .copied()
        .unwrap();
    assert!(r
        .fixture_tick(&e, 2, 0, &i)
        .unwrap()
        .guard
        .notify
        .is_empty());
    assert!(r.fixture_tick(&e, 3, 0, &i).unwrap().guard.stopped);
    let result = r
        .guard_check(
            &e,
            i.quota(3, 0, true),
            Some((v, week, Response::SnoozeUntil(903))),
        )
        .unwrap();
    assert!(result.stopped && result.pause_new);
    r.guard_check(&e, i.quota(3, 0, true), Some((v, five, Response::Allow)))
        .unwrap();
    assert_eq!(r.fixture_tick(&e, 4, 0, &i).unwrap().delivered, ["t"]);
}
#[test]
fn stop_now_blocks_until_active_threshold_is_explicitly_released() {
    let (mut r, e) = bind(Store::memory().unwrap());
    let v = r.set_guard_rules(&e, 0, vec![rule()]).unwrap();
    let i = Inputs {
        five: 9.,
        ..Default::default()
    };
    let o = r.guard_check(&e, i.quota(1, 0, true), None).unwrap();
    let k = o.active[0];
    let stopped = r
        .guard_check(&e, i.quota(1, 0, true), Some((v, k, Response::StopNow)))
        .unwrap();
    assert!(stopped.stopped && stopped.pause_new);
    assert!(r
        .guard_check(&e, i.quota(2, 0, true), Some((v + 1, k, Response::Allow)))
        .is_err());
    r.guard_check(&e, i.quota(2, 0, true), Some((v, k, Response::AllowWindow)))
        .unwrap();
    assert!(
        !r.guard_check(&e, i.quota(2, 0, true), None)
            .unwrap()
            .pause_new
    );
}
#[test]
fn invalid_inputs_do_not_replace_good_config() {
    let (r, e) = bind(Store::memory().unwrap());
    let bad = Inputs {
        five: f64::NAN,
        ..Default::default()
    };
    assert!(r.save_fixture_config(&e, &bad).is_err());
    assert_eq!(r.restore_fixture_config(&e).unwrap().five, 80.);
}
