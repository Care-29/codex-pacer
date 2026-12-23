use codex_pacer_core::{
    fixture::{Inputs, Reply},
    taskdesk::{Action, Editor, When},
    Epoch, Runtime, Store,
};
fn core() -> (Runtime, Epoch) {
    let mut r = Runtime::new(Store::memory().unwrap());
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "fixture-only").unwrap();
    r.finish_sync(&e).unwrap();
    (r, e)
}
fn doc(id: &str, when: When, v: Option<i64>) -> Editor {
    Editor {
        id: id.into(),
        version: v,
        target: "演示对话-A".into(),
        body: "synthetic body".into(),
        when,
        queued: false,
    }
}
#[test]
fn four_triggers_and_stale_edit_is_atomic() {
    let (mut r, e) = core();
    for (name, w) in [
        ("at", When::At { at: 101 }),
        ("relative", When::After { seconds: 2 }),
        ("five", When::Five),
        ("week", When::Week),
    ] {
        r.save_fixture_task(&e, doc(name, w, None), 100, true)
            .unwrap()
    }
    let p = r.plans(&e).unwrap();
    assert_eq!(
        p.iter().map(|p| p.due).collect::<Vec<_>>(),
        [101, 102, 18000, 604800]
    );
    let mut d = doc("at", When::Keep, Some(1));
    d.target = "演示对话-B".into();
    d.body = "edited".into();
    r.save_fixture_task(&e, d, 103, true).unwrap();
    assert!(r
        .save_fixture_task(&e, doc("at", When::Week, Some(1)), 104, true)
        .is_err());
    assert_eq!(r.body(&e, "at").unwrap(), "edited");
    assert_eq!(r.plans(&e).unwrap()[0].due, 101);
    assert!(r
        .save_fixture_task(&e, doc("bad", When::Five, None), 100, false)
        .is_err());
    assert!(r.body(&e, "bad").is_err());
}
#[test]
fn copies_are_drafts_pause_preserved_and_wrong_retries_fail() {
    let (mut r, e) = core();
    r.save_fixture_task(&e, doc("t", When::After { seconds: 4 }, None), 1, true)
        .unwrap();
    r.fixture_action(
        &e,
        "t",
        1,
        Action::Copy {
            new_id: "copy".into(),
        },
        2,
    )
    .unwrap();
    assert_eq!(r.plans(&e).unwrap().len(), 1);
    assert_eq!(r.body(&e, "copy").unwrap(), "synthetic body");
    for action in [
        Action::ConfirmMissed,
        Action::RetryFailed,
        Action::Received {
            attempt: "x".into(),
        },
    ] {
        assert!(r.fixture_action(&e, "t", 1, action, 3).is_err())
    }
    r.pause_plan(&e, "t", 1, true).unwrap();
    r.fixture_action(&e, "t", 2, Action::Now, 4).unwrap();
    assert!(r
        .fixture_tick(&e, 4, 0, &Inputs::default())
        .unwrap()
        .submitted
        .is_none());
}
#[test]
fn only_explicit_rejection_retries_without_bypassing_guard() {
    let (mut r, e) = core();
    r.save_fixture_task(&e, doc("t", When::At { at: 1 }, None), 1, true)
        .unwrap();
    let i = Inputs {
        reply: Reply::Rejected,
        ..Default::default()
    };
    r.fixture_tick(&e, 1, 0, &i).unwrap();
    assert!(r.fixture_action(&e, "t", 1, Action::Now, 2).is_err());
    r.fixture_action(&e, "t", 1, Action::RetryFailed, 2)
        .unwrap();
    assert!(r
        .fixture_tick(
            &e,
            2,
            0,
            &Inputs {
                five: 0.,
                ..Default::default()
            }
        )
        .unwrap()
        .submitted
        .is_none());
    assert_eq!(
        r.fixture_tick(&e, 3, 0, &Inputs::default())
            .unwrap()
            .delivered,
        ["t"]
    );
}
#[test]
fn unknown_requires_exact_attempt_and_explicit_resolution() {
    let (mut r, e) = core();
    r.save_fixture_task(&e, doc("t", When::At { at: 1 }, None), 1, true)
        .unwrap();
    let i = Inputs {
        reply: Reply::Unknown,
        ..Default::default()
    };
    r.fixture_tick(&e, 1, 0, &i).unwrap();
    let a = r.snapshot().unwrap().unresolved.remove(0);
    for action in [
        Action::RetryFailed,
        Action::Copy {
            new_id: "dup".into(),
        },
        Action::NotReceived {
            attempt: "wrong".into(),
        },
    ] {
        assert!(r.fixture_action(&e, "t", 1, action, 2).is_err())
    }
    r.fixture_action(&e, "t", 1, Action::NotReceived { attempt: a.id }, 2)
        .unwrap();
    r.fixture_tick(&e, 2, 0, &i).unwrap();
    let b = r.snapshot().unwrap().unresolved.remove(0);
    r.fixture_action(&e, "t", 2, Action::Received { attempt: b.id }, 3)
        .unwrap();
    assert!(r.snapshot().unwrap().tasks.is_empty());
}
#[test]
fn lost_positive_ack_cannot_be_discarded_for_manual_replay() {
    let (mut r, e) = core();
    r.save_fixture_task(&e, doc("t", When::At { at: 1 }, None), 1, true)
        .unwrap();
    r.fixture_tick(
        &e,
        1,
        0,
        &Inputs {
            reply: Reply::LostAck,
            ..Default::default()
        },
    )
    .unwrap();
    let a = r.snapshot().unwrap().unresolved.remove(0);
    assert!(r
        .fixture_action(&e, "t", 1, Action::NotReceived { attempt: a.id }, 1)
        .is_err());
}
#[test]
fn missed_requires_own_confirmation() {
    let (mut r, e) = core();
    r.fixture_tick(&e, 1, 0, &Inputs::default()).unwrap();
    r.save_fixture_task(&e, doc("t", When::At { at: 2 }, None), 1, true)
        .unwrap();
    r.fixture_tick(&e, 3603, 0, &Inputs::default()).unwrap();
    assert!(r.fixture_action(&e, "t", 1, Action::Now, 3603).is_err());
    r.fixture_action(&e, "t", 1, Action::ConfirmMissed, 3603)
        .unwrap();
    assert_eq!(
        r.fixture_tick(&e, 3603, 0, &Inputs::default())
            .unwrap()
            .delivered,
        ["t"]
    );
}

#[test]
fn stale_absolute_review_does_not_become_an_immediate_send() {
    use codex_pacer_core::{fixture::At, plans::Deadline};
    let (mut r, e) = core();
    let task = doc("old", When::At { at: 100 }, None);
    assert!(r.save_fixture_task(&e, task, 101, true).is_err());
    assert!(r.snapshot().unwrap().tasks.is_empty());
    r.create(&e, "draft", "演示对话-A", "synthetic").unwrap();
    assert!(r
        .schedule(&e, "draft", 1, Deadline::At { at: 100 }, false, &At(101))
        .is_err());
    assert!(r.plans(&e).unwrap().is_empty());
    assert_eq!(r.snapshot().unwrap().tasks[0].version, 1);
}
