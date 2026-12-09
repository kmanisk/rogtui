# Telemetry performance — 2026-12-09

## Scope

Keep hardware control behavior, RGB animation cadence, AC transition checks and
logging unchanged. RGB tab non-telemetry effects no longer request complete
sensor snapshots every second; Dashboard, Fan, Power and System retain their
previous scheduling policy. Headless and interactive effects share the same
telemetry dependency predicate. While the RGB tab does not sample, temperature
history is not updated (as with the existing hardware-only RGB modes).

The real backend now reads only the panel overdrive and supported ambient
light sensor (ALS) settings from Armoury when building SensorData. The
short-lived D-Bus proxies explicitly disable property caching; full inventory
queries and setters remain unchanged. An unavailable setting is still None;
a failed current-value read retains the existing false fallback.

## Live measurement

Reproduce with:
```sh
cargo run --locked --offline --example telemetry_bench
```

Read-only, one warmup then 8 samples spaced one second apart; current-thread
Tokio, debug profile, ASUS TUF F16, active NVIDIA GPU, CachyOS 7.3.8, Rust 1.100.1.
The backend before and after was measured on the same machine, sequentially.

| Metric | Before (us) | After (us) |
|---|---:|---:|
| Minimum | 21564 | 8073 |
| Median | 28708 | 8721 |
| Maximum | 79419 | 10427 |

Before: 57358, 62242, 30396, 21564, 24679, 79419, 24184, 27021.
After: 9297, 8195, 8847, 8073, 8655, 8788, 8135, 10427.

Median latency reduced 69.6% (3.29x). All samples returned identical display
fields (overdrive Some(true), auto_brightness None). This is elapsed time for
the sensor read, not a CPU, power, startup or whole-application benchmark.
ALS-present laptops, failure injection, hardware writes and long-duration
effect performance have not been tested. No hardware settings were changed.

For an RGB animation that doesn't read telemetry, a minute of steady RGB-tab
use now schedules zero rather than about sixty full reads (excluding initial
application setup and metric logging).

## Verification

- Baseline: 57 tests passed; candidate: 59 tests passed, including exhaustive
  effect/tab polling policy regressions.
- cargo check --locked --offline --all-targets: passed.
- cargo clippy --locked --offline --all-targets --all-features: passed with
  existing source/manifest warnings (not a warning-denied pass).
- cargo build --release --locked --offline: passed.
- git diff --check: passed.
- cargo fmt --check: existing repository-wide formatting debt; baseline
  showed 373 diff hunks. New benchmark and polling test formatted separately.
- No manifest, lockfile, toolchain, install, or deployment changes.

Skills: rust-engineering and domain-routing, rust-skills, rust-performance,
rust-tui-ratatui, rust-testing; perf-profile-first, own-borrow-over-clone,
mem-avoid-format (no gratuitous formatting/allocator changes).

### Release mock smoke

An isolated temporary HOME and PTY (104x30) launched the candidate release
binary with --mock --no-color, switched to RGB with 4, and exited cleanly
with q. A five-second idle sample measured 50 ms process CPU time (1.00% of
one core), RSS 4828 KiB and PSS 2511 KiB. This is a candidate-only observation
with coarse process CPU accounting, not evidence of an idle CPU improvement
or a real hardware daemon resource measurement.

Release binary size: 3,092,944 bytes. SHA-256:
5da4e52ee4b44825dddf6352bb1fbed46fc016ee4665e4e06af8501142c36856

## Phase 2: dashboard rendering and profile navigation

The dashboard chart groups consecutive Braille cells of the same style into
a single text span instead of allocating an individual String per nonblank
cell. Rendered glyphs, colors and positions remain identical. Benchmark:
```sh
cargo run --locked --offline --release --example render_bench
```
Five batches of 300 full mock dashboard draws per terminal size; 60 deterministic
temperature samples per chart. Sequential release builds, same host. Median
batch times (microseconds):

| Terminal | Before | After | Latency reduction |
|---|---:|---:|---:|
| 80x24 | 28421 | 27094 | 4.7% |
| 104x30 | 38955 | 36765 | 5.6% |
| 200x50 | 69322 | 63142 | 8.9% |

Exact buffer symbol/style hashes matched at all three sizes before the
intentional footer change. The benchmark is a mock full-frame render test,
not terminal input-to-display latency or a sustained CPU-use benchmark.

Dash now accepts h/Left and l/Right to cycle profiles, with Enter/Space and p
cycling forward. The Power profile row uses the same request/apply path.
All interactive profile switches check all staged fan curves before changing
hardware; cancellation retains edits. On successful profile change the
target profile's curves are reloaded; a failed reload clears stale curves
rather than risking applying an old profile's curves to the new one. A failed
profile setter retains the old staged curves. Two new mock keyboard tests
cover both tabs, wrapping, cancellation, confirmation and non-selected fan
edits. The dashboard footer and help advertise the controls.

No additional dependency, animation frequency, fan safety threshold, or
GPU-mode change. Automatic AC/battery transitions are outside the interactive
profile refactor. Repository-wide formatting debt is pre-existing.

### Phase 2 live verification

On the ASUS TUF F16, the release candidate ran in an isolated PTY and
temporary HOME (no live RGB preference writes). Dashboard h/l changed the
actual Linux platform profile balanced -> quiet -> balanced; Power h/l did
the same. Each transition was verified against sysfs and asusd D-Bus.
Clean exit, original balanced profile and 60% charge limit verified.
All 61 automated tests, all-target check, Clippy (existing warnings),
release build and git diff --check passed. The locally installed binary
was atomically replaced and passed --check; the prior executable was
retained for rollback. No version bump, new service or release publication.
