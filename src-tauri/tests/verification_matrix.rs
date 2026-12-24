use codex_pacer_core::{
    fixture::{Inputs, Reply},
    guard::{Action, Level, Rule},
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
fn add(r: &mut Runtime, e: &Epoch, id: &str, target: &str, when: When, queue: bool, now: i64) {
    r.save_fixture_task(
        e,
        Editor {
            id: id.into(),
            version: None,
            target: target.into(),
            body: "fixture".into(),
            when,
            queued: queue,
        },
        now,
        true,
    )
    .unwrap();
}
#[test]
fn busy_head_cannot_be_overtaken_by_native_queue_but_other_targets_progress() {
    let (mut r, e) = bind(Store::memory().unwrap());
    for (id, target, queue) in [
        ("one", "演示对话-A", false),
        ("two", "演示对话-A", true),
        ("other", "演示对话-B", true),
    ] {
        add(&mut r, &e, id, target, When::At { at: 100 }, queue, 99);
    }
    let i = Inputs {
        idle: false,
        ..Default::default()
    };
    let first = r.fixture_tick(&e, 100, 0, &i).unwrap();
    assert_eq!(first.delivered, ["other"]);
    assert!(r.fixture_tick(&e, 101, 0, &i).unwrap().submitted.is_none());
    assert_eq!(
        r.fixture_tick(&e, 102, 0, &Inputs::default())
            .unwrap()
            .delivered,
        ["one"]
    );
    assert_eq!(r.fixture_tick(&e, 103, 0, &i).unwrap().delivered, ["two"]);
}
#[test]
fn idle_notify_and_panel_do_not_interrupt_until_work_exists() {
    let (mut r, e) = bind(Store::memory().unwrap());
    r.set_guard_rules(
        &e,
        0,
        vec![Rule {
            revision: 1,
            days: 127,
            all_day: true,
            start: 0,
            end: 0,
            levels: vec![
                Level {
                    id: 1,
                    window: Window::FiveHours,
                    threshold: 50.,
                    action: Action::Notify,
                },
                Level {
                    id: 2,
                    window: Window::Week,
                    threshold: 50.,
                    action: Action::Alert,
                },
            ],
        }],
    )
    .unwrap();
    let i = Inputs {
        five: 20.,
        week: 20.,
        ..Default::default()
    };
    let idle = r.fixture_tick(&e, 1, 0, &i).unwrap();
    assert_eq!(idle.guard.active.len(), 2);
    assert!(idle.guard.notify.is_empty());
    add(
        &mut r,
        &e,
        "task",
        "演示对话-A",
        When::At { at: 2 },
        false,
        2,
    );
    let work = r.fixture_tick(&e, 2, 0, &i).unwrap();
    assert_eq!(work.guard.notify.len(), 2);
    assert_eq!(work.delivered, ["task"]);
}
#[test]
fn disk_restart_defers_unknown_but_eligible_other_target_survives() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("test");
    let (mut r, e) = bind(Store::open_private(&path).unwrap());
    add(
        &mut r,
        &e,
        "unknown",
        "演示对话-A",
        When::At { at: 100 },
        false,
        100,
    );
    add(&mut r, &e, "other", "演示对话-B", When::Five, true, 100);
    let i = Inputs {
        reply: Reply::Unknown,
        ..Default::default()
    };
    r.fixture_tick(&e, 100, 0, &i).unwrap();
    drop(r);
    let (mut r, e) = bind(Store::open_private(&path).unwrap());
    let report = r
        .fixture_tick(&e, 18000 + 3600, 60, &Inputs::default())
        .unwrap();
    assert_eq!(report.delivered, ["other"]);
    assert_eq!(r.snapshot().unwrap().unresolved[0].task, "unknown");
    assert!(r
        .fixture_tick(&e, 21601, 60, &Inputs::default())
        .unwrap()
        .submitted
        .is_none());
}

#[test]
fn pending_manual_review_is_not_a_work_request_but_a_busy_fixture_is() {
    let (mut r, e) = bind(Store::memory().unwrap());
    add(
        &mut r,
        &e,
        "unknown",
        "演示对话-A",
        When::At { at: 1 },
        true,
        1,
    );
    r.fixture_tick(
        &e,
        1,
        0,
        &Inputs {
            reply: Reply::Unknown,
            ..Default::default()
        },
    )
    .unwrap();
    r.set_guard_rules(
        &e,
        0,
        vec![Rule {
            revision: 8,
            days: 127,
            all_day: true,
            start: 0,
            end: 0,
            levels: vec![Level {
                id: 8,
                window: Window::Week,
                threshold: 99.,
                action: Action::Alert,
            }],
        }],
    )
    .unwrap();
    assert!(r
        .fixture_tick(&e, 2, 0, &Inputs::default())
        .unwrap()
        .guard
        .notify
        .is_empty());
    assert_eq!(
        r.fixture_tick(
            &e,
            3,
            0,
            &Inputs {
                idle: false,
                ..Default::default()
            }
        )
        .unwrap()
        .guard
        .notify
        .len(),
        1
    );
}

#[test]
fn process_exit_preserves_unknown_and_ack_evidence_separately() {
    const ENV: &str = "PACER_FIXTURE_SUBPROCESS_VERIFY";
    if let Some(dir) = std::env::var_os(ENV) {
        let (mut r, e) = bind(Store::open_private(std::path::Path::new(&dir)).unwrap());
        add(
            &mut r,
            &e,
            "unknown",
            "演示对话-A",
            When::At { at: 11 },
            false,
            10,
        );
        add(
            &mut r,
            &e,
            "with-proof",
            "演示对话-B",
            When::At { at: 11 },
            false,
            10,
        );
        r.fixture_tick(
            &e,
            11,
            0,
            &Inputs {
                reply: Reply::Unknown,
                ..Default::default()
            },
        )
        .unwrap();
        r.fixture_tick(
            &e,
            12,
            0,
            &Inputs {
                reply: Reply::LostAck,
                ..Default::default()
            },
        )
        .unwrap();
        // Exit only this disposable test child without running Rust destructors.
        std::process::exit(0)
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("test-only");
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "process_exit_preserves_unknown_and_ack_evidence_separately",
            "--nocapture",
        ])
        .env(ENV, &dir)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let (mut r, e) = bind(Store::open_private(&dir).unwrap());
    assert_eq!(r.snapshot().unwrap().unresolved.len(), 2);
    let offline = r
        .fixture_tick(
            &e,
            13,
            0,
            &Inputs {
                online: false,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(offline.submitted.is_none() && offline.delivered.is_empty());
    let back = r.fixture_tick(&e, 14, 0, &Inputs::default()).unwrap();
    assert!(back.submitted.is_none());
    assert_eq!(back.delivered, ["with-proof"]);
    assert_eq!(r.snapshot().unwrap().unresolved[0].task, "unknown");
}
