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
