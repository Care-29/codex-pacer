use codex_pacer_core::fixture::At;
use codex_pacer_core::scheduler::{Decision, ResetProof, State, Target};
use codex_pacer_core::{live::Message, taskdesk::When, Epoch, Runtime, Store};
fn bind(store: Store) -> (Runtime, Epoch) {
    let mut r = Runtime::new(store);
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "desktop/qa").unwrap();
    r.finish_sync(&e).unwrap();
    (r, e)
}
fn save(r: &mut Runtime, e: &Epoch) {
    r.save_message(
        e,
        Message {
            id: "synthetic".into(),
            version: None,
            target: "synthetic-target".into(),
            body: "synthetic pause".into(),
            when: When::At { at: 15 },
            accept_queue: true,
        },
        10,
    )
    .unwrap();
}
fn decision(r: &Runtime, e: &Epoch, now: i64, missed: u64, guard_allows: bool) -> Decision {
    r.review(e, &At(now), |_| State {
        environment_ready: true,
        manual_pause: false,
        unresolved: false,
        missed_seconds: Some(missed),
        target: Target::ActivityUnknown,
        native_queue_supported: true,
        quota_available: Some(true),
        guard_allows: Some(guard_allows),
        reset: ResetProof::Unknown,
    })
    .unwrap()
    .remove(0)
    .1
}
#[test]
fn manual_pause_gap_must_not_expire_never_due_task() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("private");
    let (mut r, e) = bind(Store::open_private(&db).unwrap());
    save(&mut r, &e);
    r.pause_plan_at(&e, "synthetic", 1, true, 11).unwrap();
    drop(r);
    let (mut r, e) = bind(Store::open_private(&db).unwrap());
    // User resumes before the first worker review after long intentional pause.
    r.pause_plan_at(&e, "synthetic", 2, false, 5000).unwrap();
    let missed = r.desktop_gaps(&e, 5000).unwrap()["synthetic"];
    assert_eq!(missed, 0);
    assert_eq!(decision(&r, &e, 5000, missed, true), Decision::Eligible(15));
}
#[test]
fn genuine_missed_evidence_is_not_cleared_by_manual_pause_or_resume() {
    let (mut r, e) = bind(Store::memory().unwrap());
    save(&mut r, &e);
    assert_eq!(r.desktop_gaps(&e, 3616).unwrap()["synthetic"], 3601);
    r.pause_plan_at(&e, "synthetic", 1, true, 3620).unwrap();
    r.pause_plan_at(&e, "synthetic", 2, false, 8000).unwrap();
    let gap = r.desktop_gaps(&e, 8000).unwrap()["synthetic"];
    assert_eq!(gap, 3601);
    assert_eq!(decision(&r, &e, 8000, gap, true), Decision::ConfirmMissed);
}
#[test]
fn predeadline_pause_boundary_does_not_count_time_before_due() {
    let (mut r, e) = bind(Store::memory().unwrap());
    save(&mut r, &e);
    r.pause_plan_at(&e, "synthetic", 1, true, 11).unwrap();
    r.pause_plan_at(&e, "synthetic", 2, false, 12).unwrap();
    let gap = r.desktop_gaps(&e, 3615).unwrap()["synthetic"];
    assert_eq!(gap, 3600);
    assert_eq!(decision(&r, &e, 3615, gap, true), Decision::Eligible(15));
}
#[test]
fn continuous_guard_wait_does_not_consume_missed_allowance() {
    let (mut r, e) = bind(Store::memory().unwrap());
    save(&mut r, &e);
    let gap = r.desktop_gaps(&e, 15).unwrap()["synthetic"];
    assert_eq!(decision(&r, &e, 15, gap, false), Decision::WaitGuard);
    for t in (16..=4016).step_by(2) {
        assert_eq!(r.desktop_gaps(&e, t).unwrap()["synthetic"], 0);
    }
    let gap = r.desktop_gaps(&e, 4016).unwrap()["synthetic"];
    assert_eq!(decision(&r, &e, 4016, gap, true), Decision::Eligible(15));
}
