use codex_pacer_core::{Epoch, Error, Mode, Runtime, Store};
use std::fs;
use tempfile::tempdir;
fn fresh() -> Runtime {
    Runtime::new(Store::memory().unwrap())
}
fn ready(r: &mut Runtime, key: &str) -> Epoch {
    let probe = r.observe_desktop(true);
    let g = r.confirm_identity(&probe, key).unwrap();
    r.finish_sync(&g).unwrap();
    g
}
#[test]
fn standby_unbound_syncing_are_closed_even_with_current_token() {
    let mut r = fresh();
    let s = r.snapshot().unwrap();
    assert_eq!(s.mode, Mode::Standby);
    assert!(matches!(
        r.create(&s.epoch, "id", "room", "s"),
        Err(Error::NotReady)
    ));
    let p = r.observe_desktop(true);
    assert!(matches!(
        r.create(&p, "id", "room", "s"),
        Err(Error::NotReady)
    ));
    assert!(matches!(r.confirm_identity(&p, "   "), Err(Error::Invalid)));
    let g = r.confirm_identity(&p, "A").unwrap();
    assert_eq!(r.snapshot().unwrap().mode, Mode::Syncing);
    assert!(matches!(
        r.reserve(&g, "id", "room", 1),
        Err(Error::NotReady)
    ));
    r.finish_sync(&g).unwrap();
    r.create(&g, "id", "room", "fixture").unwrap();
}
#[test]
fn invalidation_hides_old_data_and_ignores_late_callbacks() {
    let mut r = fresh();
    let a = ready(&mut r, "A");
    r.create(&a, "id", "room", "A-only").unwrap();
    let open = r.reserve(&a, "id", "room", 1).unwrap();
    let p = r.observe_desktop(true);
    assert!(r.snapshot().unwrap().tasks.is_empty());
    assert!(matches!(r.body(&a, "id"), Err(Error::Stale)));
    let b = r.confirm_identity(&p, "B").unwrap();
    assert!(matches!(r.finish_sync(&a), Err(Error::Stale)));
    assert!(r.finish_sync(&b).unwrap().unresolved.is_empty());
    assert!(matches!(r.received(&a, &open), Err(Error::Stale)));
    assert!(matches!(r.received(&b, &open), Err(Error::Conflict)));
    r.create(&b, "id", "room", "B-only").unwrap();
    assert_eq!(r.body(&b, "id").unwrap(), "B-only");
    let a2 = ready(&mut r, "A");
    assert_ne!(a, a2);
    assert_eq!(r.snapshot().unwrap().unresolved, vec![open]);
    assert!(matches!(
        r.edit(&a2, "id", 1, "other", "replaced"),
        Err(Error::Conflict)
    ));
}
#[test]
fn logout_invalidates_pending_identity_and_pending_sync() {
    let mut r = fresh();
    let p = r.observe_desktop(true);
    r.observe_desktop(false);
    assert!(matches!(r.confirm_identity(&p, "A"), Err(Error::Stale)));
    let p = r.observe_desktop(true);
    let g = r.confirm_identity(&p, "A").unwrap();
    r.observe_desktop(false);
    assert!(matches!(r.finish_sync(&g), Err(Error::Stale)));
    assert_eq!(r.snapshot().unwrap().mode, Mode::Standby);
}
#[test]
fn stale_versions_never_retarget_or_delete_pending_claims() {
    let mut r = fresh();
    let e = ready(&mut r, "A");
    r.create(&e, "id", "room", "fixture").unwrap();
    r.edit(&e, "id", 1, "next", "edited").unwrap();
    assert!(matches!(
        r.reserve(&e, "id", "room", 1),
        Err(Error::Conflict)
    ));
    assert!(matches!(r.remove(&e, "id", 1), Err(Error::Conflict)));
    let a = r.reserve(&e, "id", "next", 2).unwrap();
    assert!(matches!(
        r.edit(&e, "id", 2, "else", "fixture"),
        Err(Error::Conflict)
    ));
    assert!(matches!(r.remove(&e, "id", 2), Err(Error::Conflict)));
    let mut wrong = a.clone();
    wrong.target = "room".into();
    assert!(matches!(r.received(&e, &wrong), Err(Error::Conflict)));
    assert_eq!(r.snapshot().unwrap().unresolved, vec![a.clone()]);
    r.received(&e, &a).unwrap();
    assert!(r.snapshot().unwrap().tasks.is_empty());
    assert!(matches!(r.body(&e, "id"), Err(Error::Conflict)));
    assert!(matches!(r.received(&e, &a), Err(Error::Conflict)));
}
#[test]
fn process_restart_and_window_reload_are_not_delivery_attempts() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("private");
    let mut r = Runtime::new(Store::open_private(&path).unwrap());
    let e = ready(&mut r, "A");
    r.create(&e, "id", "room", "private fixture").unwrap();
    let open = r.reserve(&e, "id", "room", 1).unwrap();
    for _ in 0..2 {
        let s = r.snapshot().unwrap();
        assert_eq!(s.epoch, e);
        assert_eq!(s.unresolved, vec![open.clone()]);
    }
    drop(r);
    let mut reopened = Runtime::new(Store::open_private(&path).unwrap());
    assert!(reopened.snapshot().unwrap().tasks.is_empty());
    let next = ready(&mut reopened, "A");
    assert!(matches!(
        reopened.reserve(&e, "id", "room", 1),
        Err(Error::Stale)
    ));
    assert!(matches!(
        reopened.reserve(&next, "id", "room", 1),
        Err(Error::Conflict)
    ));
    assert_eq!(reopened.snapshot().unwrap().unresolved, vec![open.clone()]);
    reopened.received(&next, &open).unwrap();
}
#[test]
fn existing_foreign_or_newer_database_is_never_initialized() {
    use rusqlite::Connection;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("db");
    fs::create_dir(&path).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    let file = path.join("tasks.sqlite3");
    let db = Connection::open(&file).unwrap();
    #[cfg(unix)]
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    db.execute("CREATE TABLE unrelated(x TEXT)", []).unwrap();
    assert!(matches!(
        Store::open_private(&path),
        Err(Error::Incompatible)
    ));
    db.pragma_update(None, "user_version", 99).unwrap();
    assert!(matches!(
        Store::open_private(&path),
        Err(Error::Incompatible)
    ));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='tasks'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}
#[cfg(unix)]
#[test]
fn rejects_symlinks_or_public_database_directory() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let tmp = tempdir().unwrap();
    let p = tmp.path().join("private");
    drop(Store::open_private(&p).unwrap());
    let alias = tmp.path().join("alias");
    symlink(&p, &alias).unwrap();
    assert!(matches!(Store::open_private(&alias), Err(Error::Invalid)));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(Store::open_private(&p), Err(Error::Invalid)));
}

#[cfg(windows)]
#[test]
fn windows_rejects_shared_database_file() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path().join("private");
    drop(Store::open_private(&dir).unwrap());
    fs::hard_link(dir.join("tasks.sqlite3"), tmp.path().join("alias")).unwrap();
    assert!(matches!(Store::open_private(&dir), Err(Error::Invalid)));
}
