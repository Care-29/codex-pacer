use codex_pacer_core::{
    fixture::{Execution, Inputs, Reply},
    guard::{Action, Level, Overlap, Policy, Rule},
    scheduler::Window,
    taskdesk::{Editor, When},
    Epoch, Runtime, Store,
};
fn ready() -> (Runtime, Epoch) {
    let mut r = Runtime::new(Store::memory().unwrap());
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "fixture-only").unwrap();
    r.finish_sync(&e).unwrap();
    (r, e)
}
fn add(r: &mut Runtime, e: &Epoch, id: &str, target: &str) {
    r.save_fixture_task(
        e,
        Editor {
            id: id.into(),
            version: None,
            target: target.into(),
            body: "fixture".into(),
            when: When::At { at: 100 },
            queued: false,
        },
        99,
        true,
    )
    .unwrap();
}
fn rule() -> Rule {
    Rule {
        revision: 3,
        days: 127,
        all_day: true,
        start: 0,
        end: 0,
        levels: vec![
            Level {
                id: 7,
                window: Window::FiveHours,
                threshold: 20.,
                action: Action::Stop,
            },
            Level {
                id: 9,
                window: Window::Week,
                threshold: 10.,
                action: Action::Countdown,
            },
        ],
    }
}
#[test]
fn overlap_identifies_exact_cross_midnight_segment_and_allows_touching() {
    let mut a = rule();
    a.all_day = false;
    a.days = 64;
    a.start = 22 * 60;
    a.end = 2 * 60;
    let mut b = rule();
    b.all_day = false;
    b.revision = 4;
    b.days = 1;
    b.start = 60;
    b.end = 180;
    assert_eq!(
        Policy::overlap(&[a.clone(), b.clone()]).unwrap(),
        Some(Overlap {
            first: 0,
            second: 1,
            day: 0,
            start: 60,
            end: 120
        })
    );
    b.start = 120;
    assert!(Policy::overlap(&[a, b]).unwrap().is_none());
}
#[test]
fn pending_targets_are_distinct_and_manual_and_busy_explanations_coexist() {
    let (mut r, e) = ready();
    r.set_guard_rules(&e, 0, vec![rule()]).unwrap();
    add(&mut r, &e, "one", "演示对话-A");
    add(&mut r, &e, "two", "演示对话-A");
    add(&mut r, &e, "three", "演示对话-B");
    r.pause_plan(&e, "three", 1, true).unwrap();
    let q = r
        .fixture_tick(
            &e,
            100,
            0,
            &Inputs {
                five: 0.,
                week: 0.,
                idle: false,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(q.affected_targets, 1);
    assert_eq!(q.guard.current_rule, Some(3));
    assert!(q.submitted.is_none());
    let row = q.rows.iter().find(|row| row.id == "three").unwrap();
    for s in ["Busy", "ManualPause", "FiveEmpty", "WeekEmpty", "RuleGuard"] {
        assert!(row.causes.contains(&s))
    }
    assert_eq!(row.blocking_keys.len(), 2);
    assert_eq!(row.recovery_estimate, Some(q.week_reset));
}
#[test]
fn receipt_evidence_is_independent_of_execution_and_unknown_does_not_claim_receipt() {
    for (reply, expected) in [
        (Reply::Accepted, Some(Execution::Unknown)),
        (Reply::AcceptedQueued, Some(Execution::NotStarted)),
        (Reply::AcceptedStarted, Some(Execution::Started)),
        (Reply::Rejected, None),
        (Reply::LostAck, None),
        (Reply::Unknown, None),
    ] {
        let (mut r, e) = ready();
        add(&mut r, &e, "one", "演示对话-A");
        let i = Inputs {
            reply,
            ..Default::default()
        };
        let q = r.fixture_tick(&e, 100, 0, &i).unwrap();
        assert_eq!(q.receipts.first().map(|v| v.execution), expected);
        if reply == Reply::LostAck {
            let q = r.fixture_tick(&e, 101, 0, &i).unwrap();
            assert!(q.submitted.is_none());
            assert_eq!(q.receipts[0].execution, Execution::Unknown)
        }
        if reply == Reply::Unknown {
            assert!(q.rows[0].causes.contains(&"UnknownReceipt"));
            assert!(r.fixture_tick(&e, 101, 0, &i).unwrap().receipts.is_empty())
        }
        if reply == Reply::Rejected {
            assert!(q.rows[0].causes.contains(&"ExplicitRejection"))
        }
    }
}
#[test]
fn notification_only_threshold_does_not_count_affected_sends() {
    let (mut r, e) = ready();
    let mut v = rule();
    for l in &mut v.levels {
        l.action = Action::Notify;
    }
    r.set_guard_rules(&e, 0, vec![v]).unwrap();
    add(&mut r, &e, "one", "演示对话-A");
    let q = r
        .fixture_tick(
            &e,
            100,
            0,
            &Inputs {
                five: 10.,
                week: 5.,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!q.guard.active.is_empty());
    assert!(q.guard.blocking_keys.is_empty());
    assert_eq!(q.affected_targets, 0);
    assert_eq!(q.delivered, ["one"]);
}
