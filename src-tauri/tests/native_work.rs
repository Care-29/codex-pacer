use codex_pacer_core::{
    fixture::Inputs,
    guard::{Action, Level, Rule},
    native_work::ResultKind,
    scheduler::Window,
    taskdesk::{Editor, When},
    Epoch, Runtime, Store,
};
fn bind(r: &mut Runtime, k: &str) -> Epoch {
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, k).unwrap();
    r.finish_sync(&e).unwrap();
    e
}
fn rule() -> Rule {
    Rule {
        revision: 2,
        days: 127,
        all_day: true,
        start: 0,
        end: 0,
        levels: vec![Level {
            id: 2,
            window: Window::FiveHours,
            action: Action::Stop,
            threshold: 25.,
        }],
    }
}
fn task(r: &mut Runtime, e: &Epoch) {
    r.save_fixture_task(
        e,
        Editor {
            id: "queued".into(),
            version: None,
            target: "演示对话-A".into(),
            body: "fixture".into(),
            when: When::At { at: 100 },
            queued: true,
        },
        99,
        true,
    )
    .unwrap()
}
#[test]
fn preference_is_account_private_and_persistent_but_not_event_history() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("pacer");
    let mut r = Runtime::new(Store::open_private(&dir).unwrap());
    let a = bind(&mut r, "fixture-only");
    assert!(r.native_view(&a).unwrap().ask_again);
    r.set_native_pref(&a, false).unwrap();
    let b = bind(&mut r, "another");
    assert!(r.native_view(&b).unwrap().ask_again);
    assert!(r.native_view(&a).is_err());
    assert!(r.next_fixture_event(&b).is_err());
    drop(r);
    let mut r = Runtime::new(Store::open_private(&dir).unwrap());
    let a = bind(&mut r, "fixture-only");
    assert!(!r.native_view(&a).unwrap().ask_again);
    assert!(r.native_view(&a).unwrap().pending.is_none());
}
#[test]
fn native_ask_ignore_and_ack_do_not_release_any_send_or_waive_rules() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "fixture-only");
    r.set_guard_rules(&e, 0, vec![rule()]).unwrap();
    task(&mut r, &e);
    let i = Inputs {
        five: 15.,
        ..Default::default()
    };
    assert!(r.fixture_tick(&e, 100, 0, &i).unwrap().guard.stopped);
    assert_eq!(
        r.fixture_native_started(&e, 1, "演示对话-A", &i, 100, 0)
            .unwrap(),
        ResultKind::Asked
    );
    assert_eq!(
        r.fixture_native_started(&e, 1, "演示对话-A", &i, 100, 0)
            .unwrap(),
        ResultKind::Duplicate
    );
    assert_eq!(
        r.fixture_native_started(&e, 2, "演示对话-B", &i, 101, 0)
            .unwrap(),
        ResultKind::Asked
    );
    assert_eq!(r.native_view(&e).unwrap().pending.unwrap().count, 2);
    assert!(r.acknowledge_native(&e, 1, &i, 101, 0).is_err());
    r.acknowledge_native(&e, 2, &i, 101, 0).unwrap();
    r.set_native_pref(&e, false).unwrap();
    assert_eq!(
        r.fixture_native_started(&e, 3, "演示对话-A", &i, 102, 0)
            .unwrap(),
        ResultKind::Ignored
    );
    let q = r.fixture_tick(&e, 102, 0, &i).unwrap();
    assert!(q.guard.stopped && q.submitted.is_none());
    assert_eq!(r.snapshot().unwrap().tasks.len(), 1);
}
#[test]
fn stale_released_or_unconfirmed_source_does_not_reprompt() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "fixture-only");
    r.set_guard_rules(&e, 0, vec![rule()]).unwrap();
    let i = Inputs {
        five: 15.,
        ..Default::default()
    };
    assert!(r
        .fixture_native_started(&e, 1, "invalid", &i, 100, 0)
        .is_err());
    r.fixture_native_started(&e, 1, "演示对话-A", &i, 100, 0)
        .unwrap();
    let no = Inputs {
        fresh: false,
        ..i.clone()
    };
    assert_eq!(
        r.fixture_native_started(&e, 2, "演示对话-A", &no, 101, 0)
            .unwrap(),
        ResultKind::Unavailable
    );
    assert!(r.native_view(&e).unwrap().pending.is_none());
    assert_eq!(
        r.fixture_native_started(&e, 3, "演示对话-A", &Inputs::default(), 102, 0)
            .unwrap(),
        ResultKind::NotStopped
    );
    let b = bind(&mut r, "other");
    assert!(r
        .fixture_native_started(&e, 4, "演示对话-A", &i, 103, 0)
        .is_err());
    assert!(r
        .fixture_native_started(&b, 4, "演示对话-A", &i, 103, 0)
        .is_err());
}
