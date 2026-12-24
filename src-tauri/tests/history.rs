use codex_pacer_core::{
    history::{Status, TargetInfo, PAGE, RETENTION},
    live::Message,
    taskdesk::When,
    Epoch, Runtime, Store,
};

fn bind(r: &mut Runtime, key: &str) -> Epoch {
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, key).unwrap();
    r.finish_sync(&e).unwrap();
    e
}
fn task(r: &mut Runtime, e: &Epoch, id: &str, version: Option<i64>, body: &str, now: i64) {
    r.save_message(
        e,
        Message {
            id: id.into(),
            version,
            target: "target".into(),
            body: body.into(),
            when: When::After { seconds: 5 },
            accept_queue: true,
        },
        now,
    )
    .unwrap();
}
fn info() -> TargetInfo {
    TargetInfo {
        title: Some("Fixture thread".into()),
        project_id: Some("project-fixture".into()),
        project_name: Some("Fixture project".into()),
    }
}

#[test]
fn durable_receipt_removes_active_body_but_preserves_history_exactly_once() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "desktop/a");
    task(&mut r, &e, "id", None, "synthetic\nmessage", 10);
    let a = r.begin_dispatch(&e, "id", 1, &info(), 15).unwrap();
    r.reserve_dispatch(&e, &a, 16).unwrap();
    assert!(r
        .dispatch_received(
            &e,
            &codex_pacer_core::Attempt {
                target: "wrong".into(),
                ..a.clone()
            },
            "queue",
            20
        )
        .is_err());
    r.dispatch_received(&e, &a, "queue", 20).unwrap();
    r.dispatch_received(&e, &a, "queue", 22).unwrap();
    r.dispatch_error(&e, &a, "read_timeout", 24).unwrap();
    assert!(!r.has_unfinished().unwrap());
    assert!(r.plans(&e).unwrap().is_empty());
    assert!(r.body(&e, "id").is_err());
    let d = r.dispatch_detail(&e, "id", None, 0, 24).unwrap();
    assert_eq!(d.record.status, Status::Received);
    assert_eq!(d.record.preview, "synthetic");
    assert_eq!(d.message.body, "synthetic\nmessage");
    assert_eq!(d.message.due, Some(15));
    assert_eq!(d.message.project_name.as_deref(), Some("Fixture project"));
    assert_eq!(d.attempts.items.len(), 1);
    let at = &d.attempts.items[0];
    assert_eq!(at.started_at, Some(15));
    assert_eq!(at.reserved_at, Some(16));
    assert_eq!(at.ended_at, Some(20));
    assert_eq!(at.queue_id.as_deref(), Some("queue"));
    assert!(r
        .dispatch_history(&e, Some(Status::Cancelled), 0, 24)
        .unwrap()
        .items
        .is_empty());
    assert_eq!(
        r.dispatch_history(&e, Some(Status::Received), 0, 24)
            .unwrap()
            .items
            .len(),
        1
    );
    let other = bind(&mut r, "desktop/b");
    assert!(r.dispatch_detail(&e, "id", None, 0, 25).is_err());
    assert!(r.dispatch_detail(&other, "id", None, 0, 25).is_err());
    assert!(r
        .dispatch_history(&other, None, 0, 25)
        .unwrap()
        .items
        .is_empty());
    assert!(r.dispatch_received(&other, &a, "queue", 25).is_err());
    let back = bind(&mut r, "desktop/a");
    assert_eq!(
        r.dispatch_detail(&back, "id", None, 0, 25)
            .unwrap()
            .message
            .body,
        "synthetic\nmessage"
    );
}

#[test]
fn preclaim_timeout_is_not_sent_postclaim_timeout_is_unknown_never_replays() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "desktop/a");
    task(&mut r, &e, "id", None, "old fixture", 10);
    let a = r.begin_dispatch(&e, "id", 1, &info(), 15).unwrap();
    r.dispatch_error(&e, &a, "read_timeout", 50).unwrap();
    assert!(r.snapshot().unwrap().unresolved.is_empty());
    let d = r.dispatch_detail(&e, "id", None, 0, 51).unwrap();
    assert_eq!(d.record.status, Status::NotSent);
    assert_eq!(d.attempts.items[0].reason.as_deref(), Some("read_timeout"));
    task(&mut r, &e, "id", Some(1), "new fixture", 52);
    let b = r.begin_dispatch(&e, "id", 2, &info(), 57).unwrap();
    r.reserve_dispatch(&e, &b, 58).unwrap();
    r.dispatch_error(&e, &b, "read_timeout", 92).unwrap();
    assert!(r.begin_dispatch(&e, "id", 2, &info(), 93).is_err());
    assert!(r.cancel_dispatch(&e, "id", 2, &info(), 93).is_err());
    assert_eq!(r.snapshot().unwrap().unresolved, [b.clone()]);
    let d = r.dispatch_detail(&e, "id", Some(1), 0, 93).unwrap();
    assert_eq!(d.record.status, Status::Unknown);
    assert_eq!(d.message.body, "old fixture");
    assert_eq!(d.attempts.items.len(), 2);
    r.dispatch_user_confirmed(&e, &b, 100).unwrap();
    let d = r.dispatch_detail(&e, "id", None, 0, 101).unwrap();
    assert_eq!(d.record.status, Status::UserConfirmed);
    assert_eq!(d.message.body, "new fixture");
    assert_eq!(d.attempts.items[0].queue_id, None);
    assert_eq!(d.attempts.items[0].reason.as_deref(), Some("read_timeout"));
}

#[test]
fn restart_reconciles_unfinished_history_without_replaying_and_retention_keeps_lock() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("private");
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "desktop/a");
    task(&mut r, &e, "id", None, "fixture", 10);
    let _a = r.begin_dispatch(&e, "id", 1, &info(), 15).unwrap();
    drop(r);
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "desktop/a");
    r.recover_dispatch_history(&e, 20).unwrap();
    assert_eq!(
        r.dispatch_detail(&e, "id", None, 0, 20)
            .unwrap()
            .record
            .status,
        Status::NotSent
    );
    let b = r.begin_dispatch(&e, "id", 1, &info(), 21).unwrap();
    r.reserve_dispatch(&e, &b, 22).unwrap();
    drop(r);
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "desktop/a");
    r.recover_dispatch_history(&e, 23).unwrap();
    let d = r.dispatch_detail(&e, "id", None, 0, 23).unwrap();
    assert_eq!(d.record.status, Status::Unknown);
    assert_eq!(
        d.attempts.items[0].reason.as_deref(),
        Some("receipt_not_recorded")
    );
    assert_eq!(r.snapshot().unwrap().unresolved, [b.clone()]);
    assert_eq!(
        r.dispatch_history(&e, None, 0, 23 + RETENTION - 1)
            .unwrap()
            .items
            .len(),
        1
    );
    assert!(r
        .dispatch_history(&e, None, 0, 23 + RETENTION)
        .unwrap()
        .items
        .is_empty());
    assert_eq!(r.snapshot().unwrap().unresolved, [b.clone()]);
    assert!(r
        .begin_dispatch(&e, "id", 1, &info(), 24 + RETENTION)
        .is_err());
    r.dispatch_user_confirmed(&e, &b, 24 + RETENTION).unwrap();
    let d = r
        .dispatch_detail(&e, "id", None, 0, 24 + RETENTION)
        .unwrap();
    assert_eq!(d.attempts.items[0].started_at, None);
    assert_eq!(d.record.status, Status::UserConfirmed);
}
#[test]
fn cancel_is_local_and_list_paginates_without_unrelated_messages() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "desktop/a");
    for i in 0..PAGE + 1 {
        let id = format!("fixture-{i}");
        task(&mut r, &e, &id, None, "fixture cancelled", 10);
        r.cancel_dispatch(&e, &id, 1, &info(), 20 + i as i64)
            .unwrap();
    }
    let a = r
        .dispatch_history(&e, Some(Status::Cancelled), 0, 100)
        .unwrap();
    assert!(a.more);
    assert_eq!(a.items.len(), PAGE as usize);
    let last = r.dispatch_history(&e, None, PAGE, 100).unwrap();
    assert!(!last.more);
    assert_eq!(last.items[0].id, "fixture-0");
    let d = r.dispatch_detail(&e, "fixture-0", None, 0, 100).unwrap();
    assert_eq!(d.message.body, "fixture cancelled");
    assert_eq!(d.attempts.items[0].started_at, None);
    assert!(r.snapshot().unwrap().tasks.is_empty());
}

#[test]
fn migration_v7_has_no_invented_history_and_existing_open_attempt_is_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("private");
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "desktop/a");
    task(&mut r, &e, "id", None, "legacy fixture", 10);
    let legacy = r.reserve(&e, "id", "target", 1).unwrap();
    drop(r);
    let c = rusqlite::Connection::open(db.join("tasks.sqlite3")).unwrap();
    c.execute_batch("DROP TABLE dispatch_attempts;DROP TABLE dispatch_versions;DROP TABLE dispatch_history;PRAGMA user_version=7;").unwrap();
    drop(c);
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "desktop/a");
    r.recover_dispatch_history(&e, 16).unwrap();
    assert!(r
        .dispatch_history(&e, None, 0, 16)
        .unwrap()
        .items
        .is_empty());
    assert_eq!(r.snapshot().unwrap().unresolved, [legacy.clone()]);
    r.dispatch_user_confirmed(&e, &legacy, 17).unwrap();
    let d = r.dispatch_detail(&e, "id", None, 0, 18).unwrap();
    assert_eq!(d.record.status, Status::UserConfirmed);
    assert!(d.attempts.items[0].started_at.is_none());
}

#[test]
fn exact_attempt_identity_and_reason_allowlist_are_enforced() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "desktop/a");
    task(&mut r, &e, "id", None, "fixture", 10);
    let a = r.begin_dispatch(&e, "id", 1, &info(), 15).unwrap();
    let fake = codex_pacer_core::Attempt {
        target: "not-target".into(),
        ..a.clone()
    };
    assert!(r.dispatch_error(&e, &fake, "read_timeout", 16).is_err());
    r.dispatch_error(&e, &a, "unclassified raw synthetic response", 16)
        .unwrap();
    let d = r.dispatch_detail(&e, "id", None, 0, 17).unwrap();
    assert_eq!(d.attempts.items[0].reason.as_deref(), Some("other"));
    r.cancel_dispatch(&e, "id", 1, &info(), 18).unwrap();
    assert!(r
        .save_message(
            &e,
            Message {
                id: "id".into(),
                version: None,
                target: "target".into(),
                body: "different fixture".into(),
                when: When::After { seconds: 5 },
                accept_queue: true
            },
            19
        )
        .is_err());
    let d = r.dispatch_detail(&e, "id", None, 0, 19).unwrap();
    assert_eq!(d.message.body, "fixture");
}

#[test]
fn editing_after_precheck_before_claim_never_sends_old_version() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, "desktop/a");
    task(&mut r, &e, "id", None, "synthetic old version", 10);
    let old = r.begin_dispatch(&e, "id", 1, &info(), 15).unwrap();
    task(&mut r, &e, "id", Some(1), "synthetic revised message", 16);
    assert!(r.reserve_dispatch(&e, &old, 17).is_err());
    assert!(r.snapshot().unwrap().unresolved.is_empty());
    r.dispatch_error(&e, &old, "changed", 17).unwrap();
    let before = r.dispatch_detail(&e, "id", Some(1), 0, 17).unwrap();
    assert_eq!(before.record.status, Status::NotSent);
    assert_eq!(before.message.body, "synthetic old version");
    let current = r.begin_dispatch(&e, "id", 2, &info(), 21).unwrap();
    r.reserve_dispatch(&e, &current, 22).unwrap();
    assert!(r.dispatch_received(&e, &old, "old-queue", 23).is_err());
    r.dispatch_received(&e, &current, "current-queue", 24)
        .unwrap();
    let history = r.dispatch_detail(&e, "id", None, 0, 25).unwrap();
    assert_eq!(history.message.body, "synthetic revised message");
    assert_eq!(history.attempts.items.len(), 2);
    assert_eq!(history.record.status, Status::Received);
}

#[test]
fn switching_account_midclaim_cannot_apply_late_receipt_or_replay() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let a = bind(&mut r, "desktop/a");
    task(&mut r, &a, "id", None, "synthetic account a", 10);
    let attempt = r.begin_dispatch(&a, "id", 1, &info(), 15).unwrap();
    r.reserve_dispatch(&a, &attempt, 16).unwrap();
    let b = bind(&mut r, "desktop/b");
    assert!(r.dispatch_received(&a, &attempt, "late-queue", 17).is_err());
    assert!(r
        .dispatch_received(&b, &attempt, "foreign-queue", 17)
        .is_err());
    assert!(r
        .dispatch_history(&b, None, 0, 17)
        .unwrap()
        .items
        .is_empty());
    let returned = bind(&mut r, "desktop/a");
    r.recover_dispatch_history(&returned, 18).unwrap();
    assert_eq!(r.snapshot().unwrap().unresolved, [attempt]);
    assert!(r.begin_dispatch(&returned, "id", 1, &info(), 19).is_err());
    let detail = r.dispatch_detail(&returned, "id", None, 0, 19).unwrap();
    assert_eq!(detail.record.status, Status::Unknown);
    assert_eq!(detail.message.body, "synthetic account a");
}
