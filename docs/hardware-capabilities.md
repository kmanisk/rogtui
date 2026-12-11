# Hardware capabilities

ROGTUI discovers the interfaces and properties reported by asusd's
org.freedesktop.DBus.ObjectManager at startup rather than assuming a laptop
model or probing hardcoded lid device paths.

- Keyboard mode and brightness choices use SupportedBasicModes and
  SupportedBrightness. Additional native firmware modes retain their
  reported numeric IDs. Software effects require Static mode support.
- Prefer the canonical TUF keyboard path when present; otherwise select a
  sole Aura device. Multiple ambiguous Aura devices are not guessed.
- Keyboard power controls require the Keyboard power zone. Updates preserve
  other reported power zones.
- Discover Armoury object names; an object alone is not proof of support.
  Panel toggles require a successful supported-value read. Unimplemented
  firmware attributes are inventory/report entries, not arbitrary write
  controls.
- AniMe Matrix and Slash Lighting controls appear in RGB only when their
  respective interfaces and known typed properties are reported. Supported
  controls include display enable, brightness, built-in animations and power
  policy toggles for AniMe; enable, brightness (0–255), animation mode,
  interval (0–5) and reported power/event toggles for Slash.
  Slash modes use the upstream protocol enumeration. Controls use bounded
  values, explicit typed D-Bus properties, and uncached readback; failures
  are reported rather than pretending the value was applied.
- Manual profile cycling follows reported profile choices. Missing display
  toggles are not selectable. No invented CPU/GPU/model/display values are
  used for the changed fallback paths.

Run `rogtui --capabilities` for a read-only startup inventory. Use
`rogtui --mock-rog` for an isolated synthetic ROG-style RGB tab with eight
lid controls; `rogtui --mock-rog --capabilities` prints that fixture.
The fixture does not represent a particular ASUS model.

## Verification (2026-12-09)

Live ASUS TUF Gaming F16 FX608JH, asusctl 6.5.0: discovered Aura at
/xyz/ljones/aura/tuf, firmware modes 0,1,2,10, brightness 0,1,2,3,
keyboard power zone, eleven Armoury objects and zero lid controls.
Matches asusctl info --show-supported. Object/property fixtures cover absent
and ambiguous Aura devices, reduced modes/brightness, newly discovered
Armoury names, malformed properties, bounded control changes and simulated
lid controls. Small-terminal selected-row visibility and mock keyboard
handling covered. All 74 tests pass, fmt, warning-denied Clippy, release
build, real compatibility check, and real/synthetic PTY smoke pass.
No live lid device, hardware write or capture test was possible for the ROG
features. Actual per-model firmware behavior, alternate asusd versions,
multi-device selection, arbitrary image/GIF playback, and unimplemented
interfaces (e.g. ScreenPad/XG Mobile) remain outside this qualification.
Unknown or unimplemented hardware is reported conservatively; this is not
a generic unrestricted D-Bus property editor. Discovery is a startup
snapshot, not hotplug monitoring.

Upstream API reference: https://github.com/OpenGamingCollective/asusctl/tree/main/rog-dbus/src
and local 6.5.0 CLI help and introspection. The synthetic tests are not
physical certification.

## Hardware qualification status — reliability follow-up

**Verified on the real ASUS TUF F16 (FX608JH, asusctl 6.5.0):**
capability discovery and compatibility; actual profile switching Quiet/Balanced,
charge limit 60% -> 65% -> 60%, and keyboard brightness Off -> Low -> Off.
The backend write/readback paths were invoked directly with independent sysfs
or D-Bus verification and restoration guards. Original Balanced profile,
60% charge limit, AC connected, RGB mode 0 and brightness 0 verified after
the tests. No fan-curve writes, GPU changes, lid writes or physical capture
quality tests were performed.

**Implemented, but not tested on real hardware:** ROG AniMe Matrix and Slash
lid controls, and additional advertised native Aura modes. ROG-only lid controls
are labeled experimental in the real UI. `--mock-rog` remains unchanged;
simulated discovery, rendering, navigation and property editing are tested.
Other asusd versions and laptop models are not physically qualified.

**Not implemented:** multi-device selection, runtime capability hotplug,
custom AniMe image/GIF playback, ScreenPad and XG Mobile controls. These
are not claimed as working features. Do not guess writable properties or
model support.

Manual and configured AC/battery profile options use advertised choices;
failed discovery does not invent supported profiles. Discrete platform,
battery limit, keyboard brightness/mode and display toggle writes check
actual readback. Power-policy and keyboard power-zone UI paths reconcile
observed state on failure. Animated volatile RGB is not read back on every
frame. Fault-injection coverage tests rejected and partially applied
configuration writes; broader hardware write failure paths still need
qualification.

77 automated tests passed; strict Clippy, formatting, all-target check,
locked release build, and actual TUF compatibility passed. A GitHub Actions
workflow is provided for future automated checks; the local equivalent was
run, but the hosted workflow has not run.


## RGB synchronization follow-up (2026-12-11)

The TUF's hardware brightness was High (3) while its saved RGB state was Off
(0). Both CLI and interactive startup incorrectly preferred the persisted
brightness. The running UI previously watched only rgb_state.toml.

Shared RGB reconciliation now reads the actual keyboard brightness and
native mode, and observes native mode data without writing it back.
Saved software effects are restored only when compatible with the firmware
mode; saved brightness never overrides actual hardware. Static-mode
volatile RGB is not fully readable from firmware, so its saved palette is
retained when compatible. Native data changes are observed while running.
Hardware reads occur every 500 ms or when a shortcut updates the state,
subject to scheduling and D-Bus latency. Failed readback suppresses
software-effect writes until a successful read. The daemon uses the same
reconciliation and exits when brightness is Off or a native mode takes over.

Brightness adjustments clamp to supported levels; absolute commands do
not wrap. Changing brightness does not rewrite the native mode or colors.
Atomic TOML replacement avoids partial reads; a bounded advisory lock
serializes external shortcut commands and RGB-tab edits. CLI operations
avoid unnecessary GPU telemetry. Existing Sway bindings are unchanged:
XF86KbdBrightnessDown (Fn+F2), XF86KbdBrightnessUp (Fn+F3), and XF86Launch4
(Fn+F4, next-mode). Shift+Aura still cycles presets.

84 tests pass, including stale brightness, external hardware changes,
sparse brightness levels, failure and native color readback. Real isolated
terminal acceptance used the exact shortcut commands: High -> Med -> Low
-> Off -> Low -> Med -> High, including bounded repeated presses, confirmed
kernel/D-Bus values and the visible selection. Direct brightness and mode
changes updated the UI without state file writes. Native Static -> Breathe
via next-mode passed; three concurrent down commands reached Off. Clean
exit saved the actual values. Original hardware brightness, native mode,
mode data, Breathe preset and user state file were restored. Physical
keypresses and additional ROG hardware were not tested; no hotkey remapping
or compositor reload was required. Volatile effect colors cannot be read
back exactly on every device.

Rollback/evidence: `~/.local/state/rogtui-rgb-sync-5E1Ztg/`.


## Context-sensitive RGB controls (2026-12-11)

The RGB footer and help share the mode-specific shortcut inventory. Preset,
picker and hex are available only when the effect consumes a configurable
color. Native Static/Breathe/Pulse and software Voice Pulse/Audio Pulse/Strobe
retain color controls. Audio Wave, Ambient, Theme Sync, built-in palette
animations and telemetry effects have no manual preset controls. Off and
keyboard-absent devices expose no unavailable color commands. Native modes
beyond known supported modes remain conservative.

Hidden controls cannot be activated through the keyboard or CLI preset command.
CLI status omits irrelevant preset information. External mode changes close
obsolete color editors; selection is reconciled to an available row. Speed
controls are not offered for Fire/Clouds/Strobe whose implementations do not
consume speed. Color Cycle exposes its existing direction setting. Software
preset changes apply the actual effect rather than writing palette sentinels
to the hardware.

90 automated tests passed, including all software modes, known native modes,
brightness Off, absent keyboard, modal reconciliation, footer and help renders.
Strict Clippy, formatting, all-target check, locked release build and live
read-only compatibility/mock checks passed. Previous capture cadence and
hotkey sync preserved. User confirmed latency improved in use. No new physical
effect-latency test in this UI-only pass. Existing running session is not
interrupted; reopening ROGTUI loads the installed patch.
Rollback/evidence: `~/.local/state/rogtui-contextual-rgb-dL85l6/`.
