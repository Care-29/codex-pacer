//! The ordinary-mode worker outlives WebViews. Never hold an application
//! mutex across a CLI call. Each asynchronous result is tied to its epoch.
use crate::{
    background::{minute, now},
    bridge::{self, Res, Thread, Verified},
    capsule, code, power, Core,
};
use codex_pacer_core::{
    guard::{Action, Guard, Level, Observation, Policy, Reading, Rule},
    history::{Detail, HistoryPage, Status, Summary},
    live::Message,
    plans::Plan,
    quota::Diagnostic,
    scheduler::{Decision, ResetProof, State, Target, Window},
    Attempt, Epoch, Mode, Runtime,
};
use std::{collections::HashMap, sync::Mutex};
use tauri::{Emitter, Manager, State as AppState};

#[derive(Default)]
pub struct Service(Mutex<Session>);
#[derive(Default)]
struct Session {
    binding: Option<(Epoch, Verified)>,
    retry: i64,
    next_dispatch: i64,
    status: &'static str,
    pending: Option<String>,
    received: i64,
    reasons: HashMap<String, &'static str>,
}
#[derive(serde::Serialize)]
pub struct View {
    quota: Option<Diagnostic>,
    projects: Option<Vec<bridge::sidebar::Project>>,
    threads: Vec<Thread>,
    queue_accepted: bool,
    status: &'static str,
    pending: Option<String>,
    received: bool,
    reasons: HashMap<String, &'static str>,
    rules: Vec<Rule>,
    revision: i64,
}
impl Session {
    fn bound(&self, e: &Epoch) -> Res<&Verified> {
        self.binding
            .as_ref()
            .filter(|(epoch, _)| epoch == e)
            .map(|(_, v)| v)
            .ok_or("unbound")
    }
}
#[tauri::command(async)]
pub fn live_view(service: AppState<Service>, core: AppState<Core>, epoch: Epoch) -> Res<View> {
    let h = service.0.lock().map_err(|_| "unavailable")?;
    let v = h.bound(&epoch).ok();
    let ((revision, rules), queue_accepted) = if v.is_some() {
        let runtime = core.0.lock().map_err(|_| "unavailable")?;
        (
            runtime.guard_rules(&epoch).map_err(code)?,
            runtime.desktop_queue_accepted(&epoch).map_err(code)?,
        )
    } else {
        ((0, vec![]), false)
    };
    let owner = v.map(|v| v.owner.clone());
    let mut view = View {
        queue_accepted,
        quota: v.map(|v| v.quota),
        projects: None,
        threads: v.map(|v| v.threads.clone()).unwrap_or_default(),
        status: h.status,
        pending: h.pending.clone(),
        received: (0..8).contains(&(now() - h.received)),
        reasons: h.reasons.clone(),
        rules,
        revision,
    };
    drop(h);
    if let Some(owner) = owner {
        // Follow sidebar edits on the panel refresh, independently of quota
        // polling. Never let a display-only read block the scheduler lock.
        view.projects = match bridge::sidebar::load(&owner, &mut view.threads) {
            Ok(projects) => Some(projects),
            Err("sidebar") => None,
            Err(reason) => return Err(reason),
        };
        let current = service.0.lock().map_err(|_| "unavailable")?;
        if current.bound(&epoch)?.owner != owner {
            return Err("changed");
        }
    }
    Ok(view)
}
#[tauri::command]
pub fn live_refresh(service: AppState<Service>) -> Res<()> {
    let mut h = service.0.lock().map_err(|_| "unavailable")?;
    h.retry = 0;
    h.next_dispatch = 0;
    power::signal().poke();
    Ok(())
}
#[tauri::command]
pub fn live_save(
    check: AppState<super::PanelCheck>,
    service: AppState<Service>,
    core: AppState<Core>,
    epoch: Epoch,
    message: Message,
) -> Res<i64> {
    if check.0 {
        return Err("read_only");
    }
    let h = service.0.lock().map_err(|_| "unavailable")?;
    let v = h.bound(&epoch)?;
    if v.owner != bridge::host()? || !v.threads.iter().any(|t| t.id == message.target) {
        return Err("target");
    }
    let due = core
        .0
        .lock()
        .map_err(|_| "unavailable")?
        .save_message(&epoch, message, now())
        .map_err(code)?;
    power::signal().poke();
    Ok(due)
}
#[tauri::command]
pub fn live_ack(
    service: AppState<Service>,
    core: AppState<Core>,
    epoch: Epoch,
    id: String,
) -> Res<()> {
    let h = service.0.lock().map_err(|_| "unavailable")?;
    if h.bound(&epoch)?.owner != bridge::host()? || h.pending.is_some() {
        return Err("busy");
    }
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    let attempt = r
        .snapshot()
        .map_err(code)?
        .unresolved
        .into_iter()
        .find(|a| a.id == id)
        .ok_or("unknown")?;
    r.dispatch_user_confirmed(&epoch, &attempt, now())
        .map_err(code)
}
#[tauri::command]
pub fn live_cancel(
    check: AppState<super::PanelCheck>,
    service: AppState<Service>,
    core: AppState<Core>,
    epoch: Epoch,
    id: String,
    version: i64,
) -> Res<()> {
    if check.0 {
        return Err("read_only");
    }
    let h = service.0.lock().map_err(|_| "unavailable")?;
    let v = h.bound(&epoch)?;
    if v.owner != bridge::host()? || h.pending.as_ref() == Some(&id) {
        return Err("busy");
    }
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    let task = r
        .snapshot()
        .map_err(code)?
        .tasks
        .into_iter()
        .find(|t| t.id == id && t.version == version)
        .ok_or("target")?;
    r.cancel_dispatch(
        &epoch,
        &id,
        version,
        &bridge::history_target(v, &task.target),
        now(),
    )
    .map_err(code)?;
    power::signal().poke();
    Ok(())
}
#[tauri::command]
pub fn live_history(
    service: AppState<Service>,
    core: AppState<Core>,
    epoch: Epoch,
    filter: Option<Status>,
    offset: u32,
) -> Res<HistoryPage<Summary>> {
    let h = service.0.lock().map_err(|_| "unavailable")?;
    if h.bound(&epoch)?.owner != bridge::host()? {
        return Err("changed");
    }
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .dispatch_history(&epoch, filter, offset, now())
        .map_err(code)
}
#[tauri::command]
pub fn live_history_detail(
    service: AppState<Service>,
    core: AppState<Core>,
    epoch: Epoch,
    id: String,
    version: Option<i64>,
    offset: u32,
) -> Res<Detail> {
    let h = service.0.lock().map_err(|_| "unavailable")?;
    if h.bound(&epoch)?.owner != bridge::host()? {
        return Err("changed");
    }
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .dispatch_detail(&epoch, &id, version, offset, now())
        .map_err(code)
}
#[tauri::command]
pub fn live_limits(
    service: AppState<Service>,
    core: AppState<Core>,
    epoch: Epoch,
    revision: i64,
    five: u8,
    week: u8,
) -> Res<()> {
    let h = service.0.lock().map_err(|_| "unavailable")?;
    if h.bound(&epoch)?.owner != bridge::host()? || five > 100 || week > 100 {
        return Err("unavailable");
    }
    let levels = [(Window::FiveHours, five), (Window::Week, week)]
        .into_iter()
        .enumerate()
        .map(|(i, (window, p))| Level {
            window,
            id: i as u32 + 1,
            threshold: p.into(),
            action: Action::Stop,
        })
        .collect();
    let rules = vec![Rule {
        revision: 1,
        days: 127,
        start: 0,
        end: 0,
        all_day: true,
        levels,
    }];
    core.0
        .lock()
        .map_err(|_| "unavailable")?
        .set_guard_rules(&epoch, revision, rules)
        .map_err(code)?;
    power::signal().poke();
    Ok(())
}
fn reading(v: &Verified, n: i64) -> Res<Observation> {
    // No cycle identifier is available. No reset, snooze or waiver is offered.
    let read = |remaining| {
        Some(Reading {
            cycle: 0,
            remaining,
        })
    };
    Ok(Observation {
        minute_of_week: minute(n).ok_or("clock")?,
        now: n,
        five: read(v.quota.five),
        week: read(v.quota.week),
        work_or_request: true,
        countdown_secs: 30,
    })
}
type Reviewed = Vec<(Plan, Decision)>;
fn review(r: &mut Runtime, e: &Epoch, v: &Verified, n: i64) -> Res<(Reviewed, bool)> {
    let gaps = if r.plans(e).map_err(code)?.iter().any(|p| p.due <= n) {
        r.desktop_gaps(e, n).map_err(code)?
    } else {
        HashMap::new()
    };
    let (_, rules) = r.guard_rules(e).map_err(code)?;
    let p = Policy::new(rules).map_err(code)?;
    let stop = Guard::default().evaluate(&p, reading(v, n)?).pause_new;
    let state = |plan: &Plan| State {
        environment_ready: true,
        manual_pause: false,
        unresolved: false,
        missed_seconds: Some(*gaps.get(&plan.id).unwrap_or(&0)),
        target: if plan.queued && v.threads.iter().any(|t| t.id == plan.target) {
            Target::ActivityUnknown
        } else {
            Target::Unverified
        },
        native_queue_supported: true,
        quota_available: Some(v.allowed && v.quota.five.min(v.quota.week) > 0.),
        guard_allows: Some(!stop),
        reset: ResetProof::Unknown,
    };
    Ok((r.review(e, &crate::Now(n), state).map_err(code)?, stop))
}
fn claim(
    app: &tauri::AppHandle,
    e: &Epoch,
    want: &Plan,
    attempt: &Attempt,
    v: &Verified,
) -> Res<(Attempt, String)> {
    let svc = app.state::<Service>();
    let h = svc.0.lock().map_err(|_| "unavailable")?;
    if h.bound(e)?.owner != v.owner || h.pending.as_ref() != Some(&want.id) || !bridge::eligible(v)
    {
        return Err("stale");
    }
    let core = app.state::<Core>();
    let mut r = core.0.lock().map_err(|_| "unavailable")?;
    reserve(&mut r, e, want, v, now(), Some(attempt))
}
fn reserve(
    r: &mut Runtime,
    e: &Epoch,
    want: &Plan,
    v: &Verified,
    n: i64,
    attempt: Option<&Attempt>,
) -> Res<(Attempt, String)> {
    if !bridge::eligible(v) {
        return Err("quota");
    }
    let (rows, stop) = review(r, e, v, n)?;
    if stop
        || !rows.iter().any(|(p, d)| {
            p.id == want.id
                && p.target == want.target
                && p.version == want.version
                && matches!(d, Decision::Eligible(_))
        })
    {
        return Err("changed");
    }
    if r.guard_check(e, reading(v, n)?, None)
        .map_err(code)?
        .pause_new
    {
        return Err("guard");
    }
    let body = r.body(e, &want.id).map_err(code)?;
    let a = if let Some(a) = attempt {
        if a.task != want.id || a.version != want.version || a.target != want.target {
            return Err("changed");
        }
        r.reserve_dispatch(e, a, n).map_err(code)?;
        a.clone()
    } else {
        // Retain the legacy reservation path for isolated existing core tests.
        #[cfg(test)]
        {
            r.reserve(e, &want.id, &want.target, want.version)
                .map_err(code)?
        }
        #[cfg(not(test))]
        {
            return Err("unavailable");
        }
    };
    Ok((a, body))
}
fn publish(app: &tauri::AppHandle) {
    let _ = app.emit("pacer-live-changed", ());
}
fn clear(app: &tauri::AppHandle, why: &'static str) {
    let svc = app.state::<Service>();
    let mut s = svc.0.lock().unwrap();
    let mut r = app.state::<Core>().inner().0.lock().unwrap();
    if let Ok(snap) = r.snapshot() {
        if matches!(snap.mode, Mode::Ready | Mode::Syncing) {
            r.observe_desktop(true);
        }
    }
    *s = Session {
        status: why,
        retry: now() + 10,
        ..Default::default()
    };
    capsule::clear();
    app.state::<power::Power>().0.lock().unwrap().update(false);
    publish(app)
}
fn step(app: &tauri::AppHandle) -> Res<()> {
    let service = app.state::<Service>();
    let core = app.state::<Core>();
    let snap = core.0.lock().unwrap().snapshot().map_err(code)?;
    if snap.mode == Mode::Standby {
        if service.0.lock().unwrap().binding.is_some() {
            clear(app, "offline")
        }
        return Ok(());
    }
    if snap.mode == Mode::Unbound {
        let h = service.0.lock().unwrap();
        if h.binding.is_none() && now() < h.retry {
            return Ok(());
        }
    }
    let owner = bridge::host()?;
    let refresh = {
        let h = service.0.lock().unwrap();
        if let Ok(v) = h.bound(&snap.epoch) {
            if v.owner != owner {
                return Err("changed");
            }
            let n = now();
            n >= h.retry || n < v.quota.at || n >= v.quota.five_reset.min(v.quota.week_reset)
        } else {
            snap.mode == Mode::Unbound && (now() >= h.retry || h.binding.is_some())
        }
    };
    if refresh {
        let v = bridge::poll(owner.clone())?;
        if bridge::host()? != owner {
            return Err("changed");
        }
        let mut h = service.0.lock().unwrap();
        let mut r = core.0.lock().unwrap();
        let current = r.snapshot().map_err(code)?;
        if current.epoch != snap.epoch {
            return Err("changed");
        }
        let e = if current.mode == Mode::Unbound {
            *h = Session::default();
            let e = r
                .confirm_identity(&current.epoch, &owner.partition())
                .map_err(code)?;
            r.finish_sync(&e).map_err(code)?;
            r.recover_dispatch_history(&e, now()).map_err(code)?;
            e
        } else {
            current.epoch
        };
        h.retry = v.quota.at + 60;
        h.binding = Some((e, v));
        h.status = "ready";
        publish(app);
    }
    let (e, plan, prepared) = {
        let mut h = service.0.lock().unwrap();
        let Some((e, v)) = &h.binding else {
            return Ok(());
        };
        let e = e.clone();
        let mut r = core.0.lock().unwrap();
        let n = now();
        let (rows, stop) = review(&mut r, &e, v, n)?;
        let mut reasons = HashMap::new();
        let mut next = None;
        let mut dispatch = None;
        for (p, d) in &rows {
            let reason = match d {
                Decision::Eligible(_) => {
                    if dispatch.is_none() && n >= h.next_dispatch {
                        dispatch = Some(p.clone())
                    }
                    "due"
                }
                Decision::NotDue => "scheduled",
                Decision::Paused => "paused",
                Decision::WaitQuota => "quota",
                Decision::WaitGuard => "guard",
                Decision::WaitForEarlier => "earlier",
                Decision::Reconcile => "verify",
                Decision::ConfirmMissed => "missed",
                _ => "target",
            };
            if matches!(reason, "due" | "scheduled" | "quota" | "guard" | "earlier") {
                next = Some(next.map_or(p.due, |t: i64| t.min(p.due)))
            }
            reasons.insert(p.id.clone(), reason);
        }
        let attention = reasons
            .values()
            .any(|x| matches!(*x, "target" | "missed" | "verify"));
        capsule::live(v.quota, rows.len(), attention, stop || !v.allowed, next);
        app.state::<power::Power>()
            .0
            .lock()
            .unwrap()
            .update(next.is_some());
        let info = dispatch
            .as_ref()
            .map(|p| bridge::history_target(v, &p.target))
            .unwrap_or_default();
        h.reasons = reasons;
        if app.state::<super::PanelCheck>().0 {
            return Ok(());
        }
        let Some(p) = dispatch else { return Ok(()) };
        let prepared = r
            .begin_dispatch(&e, &p.id, p.version, &info, n)
            .map_err(code)?;
        h.pending = Some(p.id.clone());
        h.status = "submitting";
        publish(app);
        (e, p, prepared)
    };
    let a = app.clone();
    let token = e.clone();
    let id = plan.id.clone();
    let claim_attempt = prepared.clone();
    let result = bridge::submit(owner.clone(), plan.target.clone(), move |v| {
        claim(&a, &token, &plan, &claim_attempt, v)
    });
    if bridge::host()? != owner {
        return Err("changed");
    }
    let mut h = service.0.lock().unwrap();
    h.pending = None;
    let mut r = core.0.lock().unwrap();
    let current = r.snapshot().map_err(code)?;
    if current.epoch != e {
        return Err("changed");
    }
    if let Err(why) = &result {
        r.dispatch_error(&e, &prepared, why, now()).map_err(code)?;
    }
    match result {
        Ok((attempt, queue_id)) => {
            if attempt != prepared {
                return Err("changed");
            }
            r.dispatch_received(&e, &attempt, &queue_id, now())
                .map_err(code)?;
            h.received = now();
            h.status = "ready";
            h.next_dispatch = now() + 1;
        }
        Err(_) if current.unresolved.iter().any(|a| a.task == id) => {
            h.status = "unknown";
        }
        Err("login" | "workspace" | "identity_unavailable" | "desktop_changed") => {
            return Err("changed")
        }
        Err(why) => {
            h.status = why;
            h.next_dispatch = now() + 15;
            h.retry = now() + 8;
        }
    }
    publish(app);
    Ok(())
}
pub fn start(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last_prune = None;
        loop {
            let ticket = power::signal().ticket();
            let n = now();
            if last_prune.is_none_or(|last| n >= last + 86400) {
                if app
                    .state::<Core>()
                    .0
                    .lock()
                    .ok()
                    .is_some_and(|r| r.prune_dispatch_history(n).is_ok())
                {
                    last_prune = Some(n);
                }
            }
            if let Err(reason) = step(&app) {
                clear(&app, reason)
            }
            power::signal().wait(ticket)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use codex_pacer_core::{taskdesk::When, Store};
    fn setup(store: Store) -> (Runtime, Epoch) {
        let mut r = Runtime::new(store);
        let p = r.observe_desktop(true);
        let e = r.confirm_identity(&p, "desktop/qa").unwrap();
        r.finish_sync(&e).unwrap();
        (r, e)
    }
    fn plan(r: &mut Runtime, e: &Epoch, n: i64) -> Plan {
        r.save_message(
            e,
            Message {
                id: "m".into(),
                target: "t".into(),
                body: "synthetic\nmessage".into(),
                when: When::At { at: n },
                accept_queue: true,
                version: None,
            },
            n - 10,
        )
        .unwrap();
        r.plans(e).unwrap().remove(0)
    }
    #[test]
    fn real_decision_blocks_zero_week_and_missing_targets() {
        let (mut r, e) = setup(Store::memory().unwrap());
        let n = now();
        let p = plan(&mut r, &e, n);
        let mut v = bridge::synthetic();
        v.quota.week = 0.;
        assert_eq!(
            review(&mut r, &e, &v, n).unwrap().0[0].1,
            Decision::WaitQuota
        );
        assert!(reserve(&mut r, &e, &p, &v, n, None).is_err());
        v.quota.week = 70.;
        v.threads.clear();
        assert!(reserve(&mut r, &e, &p, &v, n, None).is_err());
        assert!(r.snapshot().unwrap().unresolved.is_empty());
    }
    #[test]
    fn real_dual_threshold_equality_waits_and_only_safe_recovery_is_eligible() {
        let (mut r, e) = setup(Store::memory().unwrap());
        let n = now();
        let p = plan(&mut r, &e, n);
        r.set_guard_rules(
            &e,
            0,
            vec![Rule {
                revision: 1,
                days: 127,
                start: 0,
                end: 0,
                all_day: true,
                levels: vec![
                    Level {
                        window: Window::FiveHours,
                        id: 1,
                        threshold: 15.,
                        action: Action::Stop,
                    },
                    Level {
                        window: Window::Week,
                        id: 2,
                        threshold: 20.,
                        action: Action::Stop,
                    },
                ],
            }],
        )
        .unwrap();
        let mut v = bridge::synthetic();
        for (five, week) in [(15., 80.), (70., 20.), (15., 20.)] {
            v.quota.five = five;
            v.quota.week = week;
            let (rows, stop) = review(&mut r, &e, &v, n).unwrap();
            assert!(stop);
            assert_eq!(rows[0].1, Decision::WaitGuard);
            assert!(reserve(&mut r, &e, &p, &v, n, None).is_err());
        }
        v.quota.five = 15.01;
        v.quota.week = 20.01;
        assert_eq!(
            review(&mut r, &e, &v, n).unwrap().0[0].1,
            Decision::Eligible(n)
        );
        assert!(r.snapshot().unwrap().unresolved.is_empty());
    }

    #[test]
    fn live_rechecks_change_after_due_before_claim() {
        let (mut r, e) = setup(Store::memory().unwrap());
        let n = now();
        let p = plan(&mut r, &e, n);
        let v = bridge::synthetic();
        assert!(reserve(&mut r, &e, &p, &v, n - 1, None).is_err());
        r.pause_plan_at(&e, "m", 1, true, n).unwrap();
        assert!(reserve(&mut r, &e, &p, &v, n, None).is_err());
        assert!(r.snapshot().unwrap().unresolved.is_empty());
    }

    #[test]
    fn native_queue_requires_correlated_receipt_and_uses_exact_body() {
        let (mut r, e) = setup(Store::memory().unwrap());
        let n = now();
        let p = plan(&mut r, &e, n);
        let v = bridge::synthetic();
        let prepared = r
            .begin_dispatch(
                &e,
                &p.id,
                p.version,
                &bridge::history_target(&v, &p.target),
                n,
            )
            .unwrap();
        let (a, text) = reserve(&mut r, &e, &p, &v, n, Some(&prepared)).unwrap();
        let mut sent = 0;
        let queue_id=bridge::queue(&mut |_,method,input|{
 sent+=1;
 assert_eq!(method,"thread/queue/add");
 assert_eq!(input["threadId"],p.target);
 assert_eq!(input["clientUserMessageId"],a.id);
 assert_eq!(input["input"][0]["text"],"synthetic\nmessage");
 Ok(serde_json::json!({"queuedSubmission":{"id":"item","clientUserMessageId":input["clientUserMessageId"],"input":input["input"]}}))
 },&a,&text).unwrap();
        assert_eq!(sent, 1);
        r.dispatch_received(&e, &a, &queue_id, n + 1).unwrap();
        assert!(r.snapshot().unwrap().tasks.is_empty());
        assert!(r.plans(&e).unwrap().is_empty());
        let d = r.dispatch_detail(&e, &p.id, None, 0, n + 1).unwrap();
        assert_eq!(d.record.status, Status::Received);
        assert_eq!(d.message.body, "synthetic\nmessage");
        assert_eq!(d.attempts.items[0].queue_id.as_deref(), Some("item"));
    }
    #[test]
    fn disconnect_after_submit_blocks_replay_after_restart() {
        let path = std::env::temp_dir().join(format!(
            "pacer-private-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (mut r, e) = setup(Store::open_private(&path).unwrap());
        let n = now();
        let p = plan(&mut r, &e, n);
        let v = bridge::synthetic();
        let prepared = r
            .begin_dispatch(
                &e,
                &p.id,
                p.version,
                &bridge::history_target(&v, &p.target),
                n,
            )
            .unwrap();
        let (a, text) = reserve(&mut r, &e, &p, &v, n, Some(&prepared)).unwrap();
        assert!(bridge::queue(&mut |_, _, _| Err("read_timeout"), &a, &text).is_err());
        r.dispatch_error(&e, &a, "read_timeout", n).unwrap();
        drop(r);
        let (mut r, e) = setup(Store::open_private(&path).unwrap());
        assert_eq!(
            review(&mut r, &e, &v, n + 1).unwrap().0[0].1,
            Decision::Reconcile
        );
        assert!(reserve(&mut r, &e, &p, &v, n + 1, None).is_err());
        assert_eq!(r.snapshot().unwrap().unresolved, [a]);
        let h = r.dispatch_detail(&e, &p.id, None, 0, n + 1).unwrap();
        assert_eq!(h.record.status, Status::Unknown);
        assert_eq!(h.attempts.items[0].reason.as_deref(), Some("read_timeout"));
        drop(r);
        std::fs::remove_file(path.join("tasks.sqlite3")).unwrap();
        std::fs::remove_dir(path).unwrap();
    }
}
