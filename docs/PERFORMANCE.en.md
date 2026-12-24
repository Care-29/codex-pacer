# Performance review: macOS arm64

[简体中文](PERFORMANCE.zh-CN.md) · [Project home](../README.md)

## Environment and builds

2026-12-24, Apple M4 (10 CPU cores), 16 GiB RAM, macOS 26.6.2, arm64. Both applications use the same release build profile and passed signature verification.

- **Published v0.1.0** (source tag [v0.1.0](https://github.com/Care-29/codex-pacer/tree/v0.1.0)) binary SHA-256: `737b72a587c478c95fe3c8e1f42d3f7e1786565cba0eb85cc64e79128b22f3c1`.
- **Unreleased RPC refactor candidate**, corresponding public source [50f50b3](https://github.com/Care-29/codex-pacer/commit/50f50b35773d5eb231f50ec75c8602732ca2d12f), internal version 0.1.0, binary SHA-256: `3fec2ebd7eb889e3f129fdef8a3f6301ee4ba7158d7542998cb707fc20a4370b`.

The published download is 4.65 MiB, with an 11.04 MiB logical app bundle; the independently built, unreleased candidate is 5.09 MiB as a DMG and 11.10 MiB as a bundle. Sizes exclude user data, Codex itself and system WebKit.

## Exact application measurements

| Scenario | Build | Passed | Main process RSS: median / p95 / peak (MiB) | Main process CPU: median / p95 / peak (one-core %) | Completion: median / p95 / max (s) |
|---|---|---:|---|---|---|
| Synthetic UI operations | Released | 3/3 | 96.16 / 106.55 / 107.20 | 4.21 / 27.29 / 54.84 | 8.133 / 10.338 / 10.338 |
| Synthetic UI operations | Candidate | 3/3 | 99.06 / 107.88 / 108.73 | 4.17 / 18.34 / 61.55 | 8.120 / 9.620 / 9.620 |
| Simulated delivery after close | Released | 3/3 | 104.30 / 104.86 / 104.86 | 0 / 68.08 / 68.08 | 1.236 / 1.284 / 1.284 |
| Simulated delivery after close | Candidate | 3/3 | 104.68 / 105.39 / 105.39 | 0 / 68.83 / 68.83 | 1.214 / 1.233 / 1.233 |

- Launch-to-first synthetic UI checkpoint: released 0.376 / 0.423 / 2.323 s, candidate 0.380 / 0.393 / 0.947 s (min/median/max). This is not real-account connection latency. Caches and concurrent system load were uncontrolled.
- The exact application binaries run `--ui-smoke` and `--background-smoke` with isolated HOME directories, in-memory SQLite, synthetic tasks only. UI checks include draft, guard, tasks, theme, calendar and recovery operations. Completion is the final success marker; background checks include simulated timer wait.
- RSS and accumulated CPU time sampled about every 0.2 s, excluding exited processes. CPU is delta CPU time / delta wall time; 100% is one logical core. RSS/CPU statistics pool observations over runs, using nearest-rank empirical p95. Released/candidate UI runs contributed 114/111 memory samples and 111/108 CPU intervals; each background group contributed 18 memory samples and 15 CPU intervals. The observed descendant tree contained only the main process. Independent WebKit/XPC and WindowServer overhead could not be attributed, so **these are not whole-application CPU or memory totals**. Three runs are insufficient for inferential statistics; completion p95 is descriptive.

Both builds pass with similar observed behavior. Small differences are not sufficient evidence of a speedup or regression; the fixture does not call real RPC endpoints or measure their latency. Long-duration idle RSS/CPU, energy drain, actual animation FPS, real-account scheduling, and independent WebKit overhead remain unmeasured. A hidden demo launch could not be established reliably; no visible duplicate window was substituted for idle testing.

## Supplemental ordinary-mode observation (local development build, not either release binary above)

The new local development build was already running in ordinary mode. Both pending tasks and unresolved attempts were zero at the beginning and end of a passive 75.14 s sample, roughly every 0.5 s (135 RSS samples, 134 CPU intervals). No account, window or task interactions were made. Interactive state and concurrent system load were uncontrolled, so this is not a controlled long-idle measurement.

| Metric | Median / p95 / max |
|---|---|
| Main process RSS (MiB) | 93.81 / 94.88 / 94.88 |
| Summed attributable process-tree RSS (MiB) | 94.22 / 166.72 / 187.05 |
| Main process CPU (one-core %) | 1.80 / 3.62 / 12.52 |
| Observed process-tree CPU lower bound (one-core %) | 1.80 / 3.68 / 12.52 |

Nine samples observed descendants, at most four. Summed RSS may double-count shared memory, not unique memory; short-lived children may fall between samples, so CPU is an observed lower bound. Independent WebKit/XPC services and WindowServer remain excluded. These ordinary-mode results are not a whole-app idle guarantee or directly comparable with optimized release smoke operations.

## Component benchmarks (release source)

Offline optimized Rust fixture, in-memory SQLite, future-due synthetic tasks. Three fresh stores × 30 ticks per queue size, `fixture_tick` wall time, no actual submission.

| Queued synthetic tasks | Ticks | Median / p95 / max (ms) |
|---:|---:|---|
| 0 | 90 | 0.049 / 0.091 / 0.143 |
| 10 | 90 | 0.120 / 0.145 / 0.200 |
| 100 | 90 | 0.692 / 0.733 / 0.768 |
| 500 | 90 | 3.229 / 3.378 / 3.493 |
| 1,000 | 90 | 6.346 / 8.861 / 10.605 |

Hidden native NSWindow layout microbenchmark (clang `-O2`, six themes × 50 cycles, animations disabled in test mode): collapse 0.531 / 0.795 / 7.437 ms; offscreen ring drawing 0.132 / 0.165 / 1.720 ms; restore 0.580 / 0.910 / 4.454 ms (median / p95 / max). The normal morph duration is configured to 0.22 s. These timings measure CPU-side components, not animation frame delivery, GPU FPS, or total app resource use.

The public reproduction scripts also passed on the current candidate source: both isolated smoke modes, 300 native layout cycles and 450 synthetic scheduler ticks. The 1,000-task rerun measured 6.21 / 6.64 / 7.45 ms (median / p95 / max). This rerun is not a controlled cross-version speed comparison.

## Reproduce

From the repository root, first build the release app being measured. These checks execute only synthetic local fixtures; they do not connect real accounts or modify user tasks. Do not substitute ordinary launch or `--panel-smoke`.

```sh
# Set the path to the verified build; use a separate output directory per build.
python3 -B scripts/performance/measure.py '/path/to/Codex Pacer.app' \
  --runs 3 --out build/performance-results

mkdir -p build/performance-results
clang -O2 -fobjc-arc -fblocks -Wall -Werror -framework AppKit -framework QuartzCore \
  -I desktop/native scripts/performance/capsule-bench.m \
  -o build/performance-results/capsule-bench
build/performance-results/capsule-bench > build/performance-results/native.csv

CARGO_TARGET_DIR="$PWD/build/performance-results/scheduler-target" \
  cargo run --locked --release --manifest-path scripts/performance/scheduler/Cargo.toml
```

The scripts emit sample CSV and run-level JSON for independent review. For whole-application resource claims, repeat under controlled idle conditions and measure WebKit overhead and energy separately.
