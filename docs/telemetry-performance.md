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

## Phase 3 / v0.1.4: idle scheduling and capture reliability

- Non-animated or disabled RGB uses a 250 ms UI housekeeping deadline instead
  of 50 ms; active animations retain 50 ms polling, and direct key/resize
  handling remains event-driven. External RGB/theme and AC state changes may
  now take up to a polling interval plus processing time to be observed.
- App initialization already reads the first sensor snapshot; the UI no
  longer repeats it immediately. Dynamic effect theme color reads are cached
  for 250 ms (the existing theme-file change check refreshes the cache).
- Voice-only capture avoids the unused music filter-bank calculations.
  Ambient capture reuses a bounded 16 KiB initial frame buffer (1 MiB maximum),
  with the existing crop, scale, saturation, smoothing and interval.
- Capture processes are tracked by owned Child handles. Stop terminates and
  reaps the child before joining its reader; EOF exits rather than polling a
  dead stream. Failed audio source retries are throttled to at most 1 Hz
  for the same source role. Ambient sleep is interruptible. Hardware RGB
  mode selection and brightness-off stop capture workers immediately.
- Mock mode cannot start real capture workers, read/write persistent RGB
  state, or register/stop/start the live RGB daemon. Terminal restoration
  also runs on returned initialization errors. Daemon handoff follows UI
  unregister and worker teardown.
- Manual and AC-policy profile changes reload fan curves; an automatic
  transition invalidates stale confirmations and discards staged old-profile
  edits with a status message. Failed writes do not falsely update profile
  or charge-limit state. RGB deduplication records only successful writes.
- Removed unused direct thiserror dependency, applied rustfmt, fixed Clippy
  warnings; no new dependency or compiler-flag change.

### Idle comparison

Three 6-second isolated mock RGB-tab runs per build, 104x30 PTY, no-color,
prior installed 0.1.3 versus 0.1.4 candidate (scheduler changes; subsequent
release safety fixes do not alter the measured idle path).

| Metric | Before median | After median |
|---|---:|---:|
| Context switches/s (main thread) | 38.00 | 8.67 |
| Process CPU (% of one core) | 1.000 | 0.167 |
| PSS (KiB) | 2505 | 2478 |
| Time to first Profile text (ms) | 2.24 | 1.49 |

Raw tuples (first-frame ms, main-thread context switches/s, process CPU
percent, PSS KiB):
- Before: (2.24,37.0,1.167,2493), (4.43,39.5,1.0,2505),
  (1.48,38.0,1.0,2517).
- After: (4.8,8.17,0.167,2420), (1.49,8.67,0.0,2514),
  (1.37,8.67,0.167,2478).

The context switch metric is a proxy, not a direct scheduler wakeup trace;
CPU accounting is coarse, startup samples noisy. Reproduce mock runs with
`python examples/idle_bench.py /path/to/rogtui 6`. No statistically robust
startup claim, real game FPS claim or active RGB CPU reduction claimed.
The synthetic worker tests exercise actual child lifecycle and frame handling;
physical microphone/display capture quality and prolonged gaming load remain
unqualified. Ambient still spawns grim for each frame; its external capture
cost has not been replaced or benchmarked.

### Qualification

69 tests passed in both debug and release. Strict Clippy (--all-targets
--all-features -- -D warnings), cargo fmt --all --check, cargo check
--all-targets, locked release build, compatibility audit and git diff --check
passed. Synthetic tests cover EOF, capture termination, bounded frame reuse,
ambient color, scheduler policy, AC transitions and existing keyboard/fan
guard behavior. A 62.4-second mock PTY soak completed 16 tab/profile/resize
cycles, exited cleanly and created no capture children or persistent RGB
state. This is a bounded smoke soak, not multi-hour stability certification.

Skills used: Rust engineering, performance, Ratatui, testing, ownership and
concurrency; measurement-first and minimal dependencies. Version bumped in
Cargo manifest, lockfile and PKGBUILD; local AGENTS/HANDOFF excluded from
crate package.

### Live-backend idle comparison

Same PTY benchmark, with actual ASUS D-Bus and sensor initialization and
temporary HOME. Three 6-second RGB-tab samples per build; AC remained
connected, platform profile Balanced and charge limit 60% preserved.
No capture effects were enabled.

| Metric | Before median | After median |
|---|---:|---:|
| Main-thread context switches/s | 37.17 | 10.00 |
| Process CPU (% of one core) | 1.000 | 0.167 |
| PSS (KiB) | 29226 | 30206 |
| First Profile text (ms) | 65.38 | 86.33 |

Raw tuples:
- Before: (65.38,38.17,1.0,29091), (91.53,37.17,1.0,29243),
  (63.01,36.83,1.167,29226).
- After: (42.33,10.0,0.167,30206), (93.49,8.67,0.167,30146),
  (86.33,10.33,0.333,30246).

Main-thread context switches fell 73.1%; measured process CPU fell 83.3%.
Live PSS rose about 0.96 MiB and startup results were noisy (median higher),
so neither memory nor startup improvement is claimed.
