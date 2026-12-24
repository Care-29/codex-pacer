use codex_pacer_core::{
    taskdesk::{Editor, When},
    Runtime, Store,
};
#[test]
fn directory_by_binding_recency_and_id_never_title() {
    let mut r = Runtime::new(Store::memory().unwrap());
    let p = r.observe_desktop(true);
    let e = r.confirm_identity(&p, "fixture-only").unwrap();
    r.finish_sync(&e).unwrap();
    let rows = r.fixture_directory(&e).unwrap();
    assert!(rows
        .windows(2)
        .all(|pair| pair[0].last_active >= pair[1].last_active));
    assert!(rows.iter().filter(|v| v.title == "方案复核").count() > 1);
    let draft = |target: &str| Editor {
        id: "one".into(),
        version: None,
        target: target.into(),
        body: "test".into(),
        when: When::Draft,
        queued: false,
    };
    for id in ["", "方案复核", "demo-engineering", "does-not-exist"] {
        assert!(r.save_fixture_task(&e, draft(id), 100, true).is_err())
    }
    r.save_fixture_task(&e, draft("fixture-thread-03"), 100, true)
        .unwrap();
    assert_eq!(r.snapshot().unwrap().tasks[0].target, "fixture-thread-03");
    let p = r.observe_desktop(true);
    let b = r.confirm_identity(&p, "another").unwrap();
    r.finish_sync(&b).unwrap();
    assert!(r.fixture_directory(&e).is_err());
    assert!(r.fixture_directory(&b).is_err());
    assert!(r.snapshot().unwrap().tasks.is_empty());
}
