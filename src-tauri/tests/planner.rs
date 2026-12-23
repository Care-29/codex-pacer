use codex_pacer_core::scheduler::*;
struct FakeClock(i64);
impl Clock for FakeClock {
    fn now_seconds(&self) -> i64 {
        self.0
    }
}
fn baseline() -> State {
    State {
        environment_ready: true,
        manual_pause: false,
        unresolved: false,
        missed_seconds: Some(0),
        target: Target::Idle,
        native_queue_supported: false,
        quota_available: Some(true),
        guard_allows: Some(true),
        reset: ResetProof::Unknown,
    }
}
fn run(t: Trigger, s: State) -> Decision {
    evaluate(&FakeClock(9000), t, BusyPolicy::Wait, s)
}
#[test]
fn missed_inclusive_boundary_and_unknown() {
    for (n, want) in [
        (Some(3600), Decision::Eligible(5000)),
        (Some(3601), Decision::ConfirmMissed),
        (None, Decision::ConfirmMissed),
    ] {
        assert_eq!(
            run(
                Trigger::At(5000),
                State {
                    missed_seconds: n,
                    ..baseline()
                }
            ),
            want
        );
    }
}
#[test]
fn clock_never_restarts_relative_timer_and_rejects_overflow() {
    assert_eq!(Trigger::after(100, 20).unwrap(), Trigger::At(120));
    assert!(Trigger::after(i64::MAX, 1).is_err());
    assert_eq!(run(Trigger::At(9100), baseline()), Decision::NotDue);
}
#[test]
fn reset_needs_correct_window_cycle_time_evidence() {
    let t = Trigger::Reset {
        window: Window::FiveHours,
        cycle: 1,
        expected: 120,
    };
    for (p, w) in [
        (ResetProof::Unknown, Decision::ConfirmReset),
        (
            ResetProof::Same {
                window: Window::FiveHours,
                cycle: 1,
                expected: 9200,
            },
            Decision::NotDue,
        ),
        (
            ResetProof::Same {
                window: Window::FiveHours,
                cycle: 1,
                expected: 120,
            },
            Decision::RefreshReset,
        ),
        (
            ResetProof::Advanced {
                window: Window::Week,
                from: 1,
                at: 120,
            },
            Decision::ConfirmReset,
        ),
        (
            ResetProof::Advanced {
                window: Window::FiveHours,
                from: 2,
                at: 120,
            },
            Decision::ConfirmReset,
        ),
        (
            ResetProof::Advanced {
                window: Window::FiveHours,
                from: 1,
                at: 120,
            },
            Decision::Eligible(120),
        ),
    ] {
        assert_eq!(
            run(
                t,
                State {
                    reset: p,
                    ..baseline()
                }
            ),
            w
        )
    }
    assert_eq!(
        run(
            t,
            State {
                reset: ResetProof::Advanced {
                    window: Window::FiveHours,
                    from: 1,
                    at: 120
                },
                missed_seconds: Some(8800),
                ..baseline()
            }
        ),
        Decision::ConfirmMissed
    );
}
#[test]
fn busy_unknown_or_exhausted_never_silently_fallback() {
    let t = Trigger::At(1);
    for target in [Target::Busy, Target::ActivityUnknown] {
        let s = State {
            target,
            native_queue_supported: true,
            ..baseline()
        };
        assert_eq!(run(t, s), Decision::WaitForIdle);
        assert_eq!(
            evaluate(&FakeClock(9000), t, BusyPolicy::NativeQueue, s),
            Decision::Eligible(1)
        );
    }
    assert_eq!(
        run(
            t,
            State {
                target: Target::Unverified,
                ..baseline()
            }
        ),
        Decision::TargetUnverified
    );
    for quota_available in [None, Some(false)] {
        assert_eq!(
            run(
                t,
                State {
                    quota_available,
                    ..baseline()
                }
            ),
            Decision::WaitQuota
        );
    }
    assert_eq!(run(t, baseline()), Decision::Eligible(1));
}
#[test]
fn holds_and_unknown_receipt_are_independent() {
    let t = Trigger::At(8);
    assert_eq!(
        run(
            t,
            State {
                manual_pause: true,
                ..baseline()
            }
        ),
        Decision::Paused
    );
    assert_eq!(
        run(
            t,
            State {
                unresolved: true,
                ..baseline()
            }
        ),
        Decision::Reconcile
    );
    assert_eq!(
        run(
            t,
            State {
                guard_allows: None,
                ..baseline()
            }
        ),
        Decision::WaitGuard
    );
    assert_eq!(
        run(
            t,
            State {
                guard_allows: Some(false),
                ..baseline()
            }
        ),
        Decision::WaitGuard
    );
    assert_eq!(
        run(
            t,
            State {
                environment_ready: false,
                ..baseline()
            }
        ),
        Decision::WaitEnvironment
    );
}
#[test]
fn stable_fifo_and_explicit_native_queue_capability() {
    let mut items = [(100, 3, "c"), (99, 2, "a"), (100, 1, "b")];
    ordered_candidates(&mut items);
    assert_eq!(items.map(|x| x.2), ["a", "b", "c"]);
    assert_eq!(
        evaluate(
            &FakeClock(9000),
            Trigger::At(1),
            BusyPolicy::NativeQueue,
            baseline()
        ),
        Decision::WaitForIdle
    );
}
