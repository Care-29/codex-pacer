use codex_pacer_core::{
    fixture::Inputs,
    quota::{decode, Bucket, Origin, Reason, Sample, TTL},
    scheduler::{ResetProof, Window},
    taskdesk::{Action, Editor, When},
    Epoch, Runtime, Store,
};
use serde_json::{json, Value};
fn bind(r: &mut Runtime, k: &str) -> Epoch {
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, k).unwrap();
    r.finish_sync(&e).unwrap();
    e
}
fn ready(k: &str) -> (Runtime, Epoch) {
    let mut r = Runtime::new(Store::memory().unwrap());
    let e = bind(&mut r, k);
    (r, e)
}
fn wire(a: &str, at: i64) -> Value {
    json!({"accountId":a,"rateLimitsByLimitId":{"codex":{"limitId":"codex","primary":{"windowDurationMins":10080,"usedPercent":23,"resetsAt":at+3600},"secondary":{"windowDurationMins":300,"usedPercent":10.5,"resetsAt":at+600}}}})
}
fn bound(a: &str) -> Origin<'_> {
    Origin::VerifiedDesktop { rate_account_id: a }
}
#[test]
fn reversed_first_party_windows_and_malformed_are_fail_closed() {
    let good = wire("rate", 30);
    let s = decode(bound("rate"), &good, 30).unwrap();
    assert_eq!(s.five.remaining, 89.5);
    assert_eq!(s.week.remaining, 77.);
    assert_eq!(s.proof(Window::FiveHours, 1), ResetProof::Unknown);
    assert!(decode(Origin::Detached, &good, 30).is_err());
    assert!(decode(bound("other"), &good, 30).is_err());
    for (field, val) in [
        ("usedPercent", json!(-1)),
        ("usedPercent", json!(101)),
        ("windowDurationMins", json!(10080)),
        ("resetsAt", json!(30)),
        ("resetsAt", json!("500")),
    ] {
        let mut q = good.clone();
        q["rateLimitsByLimitId"]["codex"]["secondary"][field] = val;
        assert!(decode(bound("rate"), &q, 30).is_err());
    }
}
#[test]
fn exact_refresh_boundary_ttl_and_wallclock() {
    let (mut r, e) = ready("A");
    r.pin_desktop_quota_source(&e, "rate").unwrap();
    let t = r.begin_quota(&e, 100, Reason::Timer).unwrap().unwrap();
    r.complete_desktop_quota(t, 100, bound("rate"), &wire("rate", 100))
        .unwrap();
    assert!(r.begin_quota(&e, 159, Reason::Timer).unwrap().is_none());
    assert!(r.begin_quota(&e, 160, Reason::Timer).unwrap().is_some());
    assert!(r.fresh_quota(&e, 99).unwrap().is_none());
    assert!(r.fresh_quota(&e, 100 + TTL - 1).unwrap().is_some());
    assert!(r.fresh_quota(&e, 100 + TTL).unwrap().is_none());
}
#[test]
fn stale_ticket_rebind_timeout_and_single_flight() {
    let (mut r, e) = ready("A");
    r.pin_desktop_quota_source(&e, "x").unwrap();
    let old = r.begin_quota(&e, 0, Reason::Timer).unwrap().unwrap();
    assert!(r.begin_quota(&e, 1, Reason::Manual).unwrap().is_none());
    let new = r.begin_quota(&e, 12, Reason::Timer).unwrap().unwrap();
    assert!(r
        .complete_desktop_quota(old, 12, bound("x"), &wire("x", 12))
        .is_err());
    let b = bind(&mut r, "B");
    assert!(r
        .complete_desktop_quota(new, 13, bound("x"), &wire("x", 13))
        .is_err());
    assert!(r.quota_view(&b, 13).unwrap().sampled_at.is_none());
}
#[test]
fn request_binding_and_detached_evidence_cannot_promote() {
    let (mut r, e) = ready("A");
    let run = |r: &mut Runtime, n, origin, packet: Value| {
        let t = r.begin_quota(&e, n, Reason::Event).unwrap().unwrap();
        r.complete_desktop_quota(t, n, origin, &packet)
    };
    assert!(run(&mut r, 1, bound("rate"), wire("rate", 1)).is_err());
    r.pin_desktop_quota_source(&e, "rate").unwrap();
    assert!(r.pin_desktop_quota_source(&e, "other").is_err());
    assert!(run(&mut r, 2, Origin::Detached, wire("rate", 2)).is_err());
    assert!(run(&mut r, 3, bound("other"), wire("other", 3)).is_err());
    assert!(run(&mut r, 4, bound("rate"), wire("other", 4)).is_err());
    assert!(run(&mut r, 5, bound("rate"), wire("rate", 5)).is_ok());
    assert!(r
        .quota_observation(&e, 5, 0, true, 1)
        .unwrap()
        .five
        .is_none());
}
#[test]
fn reached_reset_requires_reread_and_explicit_transition() {
    let (mut r, e) = ready("A");
    r.pin_desktop_quota_source(&e, "rate").unwrap();
    let t = r.begin_quota(&e, 10, Reason::Event).unwrap().unwrap();
    let mut q = wire("rate", 10);
    q["rateLimitsByLimitId"]["codex"]["secondary"]["resetsAt"] = json!(15);
    r.complete_desktop_quota(t, 10, bound("rate"), &q).unwrap();
    assert!(r.begin_quota(&e, 14, Reason::Timer).unwrap().is_none());
    assert!(r.fresh_quota(&e, 15).unwrap().is_none());
    let t = r.begin_quota(&e, 15, Reason::Timer).unwrap().unwrap();
    let q = wire("rate", 15);
    r.complete_desktop_quota(t, 15, bound("rate"), &q).unwrap();
    assert_eq!(
        r.fresh_quota(&e, 15)
            .unwrap()
            .unwrap()
            .proof(Window::FiveHours, 99),
        ResetProof::Unknown
    );
    let b = Bucket {
        remaining: 99.,
        reset: 99,
        cycle: Some(7),
        previous: Some((6, 13)),
    };
    let s = Sample {
        at: 20,
        five: b,
        week: b,
    };
    assert_eq!(
        s.proof(Window::FiveHours, 6),
        ResetProof::Advanced {
            window: Window::FiveHours,
            from: 6,
            at: 13
        }
    );
    assert_eq!(s.proof(Window::FiveHours, 5), ResetProof::Unknown);
}
#[test]
fn failure_backoff_reconnect_stale_manual_and_no_background_authorization() {
    let (mut r, e) = ready("fixture-only");
    let i = Inputs::default();
    let bad = Inputs {
        fresh: false,
        ..i.clone()
    };
    r.poll_fixture_quota(&e, 100, &i, Reason::Timer).unwrap();
    r.set_quota_recovery(&e, true).unwrap();
    r.poll_fixture_quota(&e, 101, &bad, Reason::Timer).unwrap();
    let q = r.quota_view(&e, 101).unwrap();
    assert_eq!(q.sampled_at, Some(100));
    assert!(q.needs_manual && !q.usable);
    assert_eq!(q.next_check, 106);
    r.poll_fixture_quota(&e, 102, &bad, Reason::Timer).unwrap();
    assert_eq!(r.quota_view(&e, 102).unwrap().next_check, 106);
    r.poll_fixture_quota(&e, 106, &bad, Reason::Timer).unwrap();
    assert_eq!(r.quota_view(&e, 106).unwrap().next_check, 116);
    r.poll_fixture_quota(&e, 107, &i, Reason::Event).unwrap();
    assert!(!r.quota_view(&e, 107).unwrap().usable);
    r.poll_fixture_quota(&e, 108, &i, Reason::Manual).unwrap();
    assert!(r.quota_view(&e, 108).unwrap().usable);
    r.poll_fixture_quota(&e, 108 + TTL, &i, Reason::Timer)
        .unwrap();
    assert!(r.quota_view(&e, 108 + TTL).unwrap().needs_manual);
}
#[test]
fn restored_summary_display_only_and_other_account_is_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("private");
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "fixture-only");
    r.poll_fixture_quota(&e, 100, &Inputs::default(), Reason::Timer)
        .unwrap();
    drop(r);
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "fixture-only");
    let q = r.quota_view(&e, 101).unwrap();
    assert_eq!(q.sampled_at, Some(100));
    assert!(q.five.is_none() && !q.usable);
    let b = bind(&mut r, "B");
    assert!(r.quota_view(&b, 101).unwrap().sampled_at.is_none());
    assert!(r.quota_view(&e, 101).is_err());
}
fn edit(id: &str, target: &str) -> Editor {
    Editor {
        id: id.into(),
        version: None,
        target: target.into(),
        body: "fixture".into(),
        when: When::At { at: 100 },
        queued: false,
    }
}
#[test]
fn per_task_exhaustion_persists_and_only_explicit_recovery_releases() {
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("private");
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "fixture-only");
    let i = Inputs {
        week: 0.,
        ..Default::default()
    };
    r.save_fixture_policy(&e, edit("manual", "演示对话-A"), 99, true, Some(true))
        .unwrap();
    r.save_fixture_policy(&e, edit("auto", "演示对话-B"), 99, true, None)
        .unwrap();
    let q = r.fixture_tick(&e, 100, 0, &i).unwrap();
    assert!(q
        .rows
        .iter()
        .any(|v| v.id == "manual" && v.state == "QuotaReview"));
    assert!(r
        .fixture_action(&e, "manual", 1, Action::ResumeQuota, 100)
        .is_err());
    drop(r);
    let mut r = Runtime::new(Store::open_private(&db).unwrap());
    let e = bind(&mut r, "fixture-only");
    let i = Inputs::default();
    let q = r.fixture_tick(&e, 101, 0, &i).unwrap();
    assert_eq!(q.delivered, ["auto"]);
    assert!(q
        .rows
        .iter()
        .any(|v| v.id == "manual" && v.state == "QuotaReview"));
    assert!(r.snapshot().unwrap().tasks[0].quota_review);
    r.fixture_action(&e, "manual", 1, Action::ResumeQuota, 102)
        .unwrap();
    assert_eq!(
        r.fixture_tick(&e, 102, 0, &i).unwrap().delivered,
        ["manual"]
    );
}
#[test]
fn a_bound_same_cycle_postponement_updates_only_that_plan_and_invalidates_old_edit() {
    use codex_pacer_core::{fixture::At, plans::Deadline, quota::Witness};
    let (mut r, e) = ready("A");
    r.pin_desktop_quota_source(&e, "rate").unwrap();
    for (id, c) in [("same", 7), ("unknown", 6)] {
        r.create(&e, id, "room", "fixture").unwrap();
        r.schedule(
            &e,
            id,
            1,
            Deadline::Five {
                cycle: c,
                expected: 110,
            },
            false,
            &At(90),
        )
        .unwrap();
    }
    let t = r.begin_quota(&e, 100, Reason::Event).unwrap().unwrap();
    let w = Witness {
        cycle: 7,
        advanced_from: None,
    };
    r.complete_desktop_quota_with_cycles(t, 100, bound("rate"), &wire("rate", 100), Some((w, w)))
        .unwrap();
    let p = r.plans(&e).unwrap();
    assert_eq!(p.iter().find(|x| x.id == "same").unwrap().due, 700);
    assert_eq!(p.iter().find(|x| x.id == "unknown").unwrap().due, 110);
    assert!(r.edit(&e, "same", 2, "room", "old").is_err());
    assert_eq!(
        r.fresh_quota(&e, 100)
            .unwrap()
            .unwrap()
            .proof(Window::FiveHours, 6),
        ResetProof::Unknown
    );
}
#[test]
fn new_epoch_and_clock_event_invalidate_inflight_sample() {
    let (mut r, e) = ready("A");
    r.pin_desktop_quota_source(&e, "rate").unwrap();
    let t = r.begin_quota(&e, 100, Reason::Timer).unwrap().unwrap();
    r.request_quota_event();
    assert!(r
        .complete_desktop_quota(t, 101, bound("rate"), &wire("rate", 101))
        .is_err());
    let t = r.begin_quota(&e, 101, Reason::Timer).unwrap().unwrap();
    r.complete_desktop_quota(t, 101, bound("rate"), &wire("rate", 101))
        .unwrap();
    assert!(r.quota_view(&e, 101).unwrap().usable);
}
