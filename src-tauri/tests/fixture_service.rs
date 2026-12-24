use codex_pacer_core::{
    fixture::{At, Inputs, Reply},
    plans::Deadline,
    Epoch, Runtime, Store,
};
fn bind(s: Store) -> (Runtime, Epoch) {
    let mut r = Runtime::new(s);
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "fixture-only").unwrap();
    r.finish_sync(&e).unwrap();
    (r, e)
}
fn add(r: &mut Runtime, e: &Epoch, id: &str, target: &str, when: i64) {
    r.create(e, id, target, "synthetic").unwrap();
    r.schedule(e, id, 1, Deadline::At { at: when }, false, &At(0))
        .unwrap();
}
#[test]
fn unknown_blocks_same_target_not_others_across_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("private");
    let (mut r, e) = bind(Store::open_private(&db).unwrap());
    let a = "演示对话-A";
    add(&mut r, &e, "one", a, 20);
    add(&mut r, &e, "two", a, 20);
    add(&mut r, &e, "three", "演示对话-B", 20);
    let mut i = Inputs {
        reply: Reply::Unknown,
        ..Default::default()
    };
    assert_eq!(
        r.fixture_tick(&e, 20, 0, &i).unwrap().submitted.as_deref(),
        Some("one")
    );
    drop(r);
    let (mut r, e) = bind(Store::open_private(&db).unwrap());
    i.reply = Reply::Accepted;
    assert_eq!(r.fixture_tick(&e, 21, 0, &i).unwrap().delivered, ["three"]);
    assert!(r.fixture_tick(&e, 22, 0, &i).unwrap().submitted.is_none());
    assert_eq!(r.snapshot().unwrap().unresolved.len(), 1);
}
#[test]
fn lost_ack_reconciles_original_on_reconnect_without_resubmit() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("private");
    let (mut r, e) = bind(Store::open_private(&db).unwrap());
    add(&mut r, &e, "t", "演示对话-A", 2);
    let mut i = Inputs {
        reply: Reply::LostAck,
        ..Default::default()
    };
    assert!(r.fixture_tick(&e, 2, 0, &i).unwrap().submitted.is_some());
    drop(r);
    let (mut r, e) = bind(Store::open_private(&db).unwrap());
    i.online = false;
    assert!(r.fixture_tick(&e, 4, 0, &i).unwrap().delivered.is_empty());
    i.online = true;
    let t = r.fixture_tick(&e, 5, 0, &i).unwrap();
    assert_eq!(t.delivered, ["t"]);
    assert!(t.submitted.is_none());
    assert!(r.snapshot().unwrap().tasks.is_empty());
}
#[test]
fn missed_wait_reject_and_unknown_target_are_not_submitted() {
    let (mut r, e) = bind(Store::memory().unwrap());
    let i = Inputs::default();
    r.fixture_tick(&e, 10, 0, &i).unwrap();
    add(&mut r, &e, "late", "演示对话-A", 15);
    assert_eq!(
        r.fixture_tick(&e, 3616, 0, &i).unwrap().rows[0].state,
        "ConfirmMissed"
    );
    add(&mut r, &e, "wrong", "unverified", 3617);
    assert!(r.fixture_tick(&e, 3617, 0, &i).unwrap().submitted.is_none());
    add(&mut r, &e, "denied", "演示对话-B", 3618);
    let reject = Inputs {
        reply: Reply::Rejected,
        ..i
    };
    r.fixture_tick(&e, 3618, 0, &reject).unwrap();
    let t = r.fixture_tick(&e, 3619, 0, &reject).unwrap();
    assert!(t.submitted.is_none());
    assert!(t.rows.iter().any(|x| x.state == "Failed"));
}
#[test]
fn stays_closed_to_nonfixture_account() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "other").unwrap();
    r.finish_sync(&e).unwrap();
    assert!(r.fixture_tick(&e, 0, 0, &Inputs::default()).is_err());
}
