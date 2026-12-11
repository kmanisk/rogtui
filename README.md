<div align="center">
  <img src="assets/logo.png" alt="rogtui logo" width="128" height="128" />
  <h1>rogtui</h1>
  <p><strong>A sleek, lightweight hardware control center for ASUS ROG and TUF laptops on Linux.</strong></p>
  <p>Like G-Helper, but built natively for your terminal. Fast, keyboard-driven, and zero bloat.</p>

  <p>
    <a href="https://crates.io/crates/rogtui"><img src="https://img.shields.io/crates/v/rogtui?style=flat-square&logo=rust&logoColor=white" alt="Crates.io version" /></a>
    <a href="https://crates.io/crates/rogtui"><img src="https://img.shields.io/crates/d/rogtui?style=flat-square&logo=rust&logoColor=white" alt="Crates.io downloads" /></a>
    <a href="https://github.com/kmanisk/rogtui/stargazers"><img src="https://img.shields.io/github/stars/kmanisk/rogtui?style=flat-square&logo=github" alt="GitHub stars" /></a>
    <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square" alt="License: MIT OR Apache-2.0" /></a>
    <img src="https://img.shields.io/badge/platform-Linux-lightgrey?style=flat-square&logo=linux&logoColor=white" alt="Platform: Linux" />
    <img src="https://img.shields.io/badge/Rust-2021-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust 2021" />
  </p>
</div>

---

![rogtui demonstration](assets/demo.gif)

> Full-resolution 60 FPS video demonstration available at [assets/demo.mp4](assets/demo.mp4).

---

## What Can rogtui Do?

`rogtui` provides full hardware control for ASUS ROG and TUF laptops through a clean, modern terminal interface. Built in Rust with throttled sensor polling and a lightweight terminal interface, it speaks directly to `asusd` and `supergfxd` over system D-Bus.

### Performance & Fan Curve Studio
- **Instant Profile Switching:** Toggle between Quiet, Balanced, and Performance modes on the fly (`h` / `l` or arrow keys on Dash and the Power profile row; `p` cycles forward).
- **8-Point Custom Fan Curves:** Calibrate custom temperature-to-PWM fan curves for CPU and GPU fans with live thermal marker tracking (`◆`).
- **AC / Battery Auto-Switching:** Automatically switch profiles when connecting or disconnecting the charger.
- **Safety Clamps:** Enforces non-decreasing fan curves and emergency cooling minimums above 80°C.

### Battery Lifespan & Power
- **Health Charge Limiter:** Set charging caps at 60% or 80% to prolong battery lifespan.
- **One-Shot Travel Override:** Charge to 100% for travel with a single keystroke (`Start ↵`), automatically resetting back to your health limit once unplugged.
- **Live Battery Wattage:** Real-time charge and discharge rates with threshold indicators.

### 18 Dynamic RGB Effects & Reactive Audio
- **Hardware Aura Modes:** Static, Breathe (with synchronized primary & secondary colors), Rainbow Cycle, and Pulse.
- **Microphone Voice Pulse:** Keyboard illuminates and dances in real-time to speech picked up by your microphone, complete with an adjustable sensitivity meter.
- **Audio Pulse & Wave:** Cava-style frequency spectrum visualizer directly across your keyboard backlight.
- **Ambient Screen Sync:** Matches keyboard colors to your active desktop window or wallpaper via Wayland.
- **Dynamic Desktop Theme Sync:** Smart palette detection synchronizes your keyboard with your active desktop theme and terminal accent colors.
- **Background Daemon:** Keep software RGB effects running smoothly in the background even after exiting (`rogtui-close` / `rogtui --daemon`).
- **ROG Lid Lighting (experimental):** AniMe Matrix and Slash controls are discovered through asusd. Implemented, but not tested on real ROG hardware. Use `rogtui --mock-rog` to test without hardware.
- **Interactive Color Picker:** 24-bit RGB/HSV color picker modal (`c`) and direct hex entry (`#`).

### Live Telemetry Dashboard
- **Sensor Monitoring:** Instant CPU and GPU temperatures with 2-minute Braille history charts.
- **Accurate Power Draw:** Real-time CPU package power in Watts and dGPU power monitoring (gracefully indicating `D3cold (0 W)` when suspended).
- **Aligned Specifications:** Clean hardware summary with memory, processor, and graphics telemetry.

### Display & Graphics MUX
- **Panel Overdrive:** Toggle 3ms response time overdrive on supported high-refresh panels.
- **GPU Mode Switching:** Integrated, Hybrid, and dedicated GPU MUX switching integration via `supergfxd`.
- **System Diagnostics:** Export comprehensive markdown diagnostic reports with one key (`y`).

---

## Screenshots

| Telemetry Dashboard | Fan Curve Calibration |
| :---: | :---: |
| ![Dashboard](assets/screenshot_dashboard.png) | ![Fan Curves](assets/screenshot_fan.png) |

| Power & Battery Lifespan | RGB Lighting & Reactive Voice |
| :---: | :---: |
| ![Power Management](assets/screenshot_power.png) | ![RGB Lighting](assets/screenshot_rgb.png) |

---

## Installation

> Note: AUR package registration is temporarily closed upstream due to an Arch Linux automated account creation pause. In the meantime, install directly via Cargo or compile locally using the included PKGBUILD.

### Cargo (crates.io)

```bash
cargo install rogtui
```

### Arch Linux / CachyOS (Local PKGBUILD)

```bash
git clone https://github.com/kmanisk/rogtui.git
cd rogtui
makepkg -si
```

### Build from Source

Use a current stable Rust toolchain (release validated with Rust 1.100.1):

```bash
git clone https://github.com/kmanisk/rogtui.git
cd rogtui
cargo build --release
install -Dm755 target/release/rogtui ~/.local/bin/rogtui
```

---

## Controls & Shortcuts

| Key | Context | Action |
| :--- | :--- | :--- |
| `Tab` / `Shift+Tab` | Global | Switch to next / previous tab |
| `1` .. `5` | Global | Jump directly to Dash, Power, Fan, RGB, or System |
| `j` / `k` or `Up` / `Down` | Lists | Navigate controls and menu items |
| `h` / `l` or `Left` / `Right` | Sliders / Menus | Adjust values, change presets, or cycle options |
| `Enter` / `Space` | Controls | Activate button, confirm modal, or open color picker |
| `m` / `M` | RGB | Cycle forward / backward through all 19 Aura effects |
| `p` / `P` | RGB | Cycle forward / backward through curated color presets |
| `b` / `B` | RGB | Adjust keyboard backlight brightness (Off, Low, Med, High) |
| `c` | RGB / Fan | Open color picker modal (RGB) / toggle custom fan curve (Fan) |
| `#` | RGB | Enter 6-digit hex color directly (e.g. `ff4080`) |
| `h` / `l` or `←` / `→` | Dashboard / Power profile row | Previous / next platform profile |
| `p` | Outside RGB | Quick cycle active platform profile |
| `w` | Fan | Write staged fan curve to hardware EC |
| `r` | Fan | Reset selected fan curve to factory BIOS defaults |
| `f` | Fan | Toggle CPU / GPU fan curve selection |
| `y` | System | Export full markdown diagnostic report |
| `?` | Global | Open keyboard shortcuts help modal |
| `q` / `Esc` | Global | Dismiss modal / exit application |

---

## Headless CLI Control & Window Manager Keybindings

You do not need to open the TUI to control keyboard lighting, presets, or effects. `rogtui` provides standalone CLI subcommands that execute directly over D-Bus.

### CLI Subcommands

| Command | Action |
| :--- | :--- |
| `rogtui aura next-mode` (or `rogtui next-effect`) | Cycle to the next Aura effect (hardware and software) |
| `rogtui aura prev-mode` (or `rogtui prev-effect`) | Cycle to the previous Aura effect |
| `rogtui aura next-preset` (or `rogtui next-preset`) | Cycle forward through curated color presets |
| `rogtui aura prev-preset` (or `rogtui prev-preset`) | Cycle backward through curated color presets |
| `rogtui aura toggle` (or `rogtui toggle-rgb`) | Toggle keyboard backlighting on or off |
| `rogtui aura brightness [up\|down\|off\|low\|med\|high\|0-3]` | Set brightness level directly |
| `rogtui aura status` | Print current Aura mode, color preset, and brightness |
| `rogtui --close` | Stop the background daemon and turn off RGB lighting |

### Background Daemon & Live State Synchronization

- **Autonomous Daemon Management:** If an active software effect (such as Audio Pulse, Audio Wave, Ambient Audio Sync, Rainbow Wave, or Thermal Heatmap) is selected, `rogtui` automatically manages the background daemon (`rogtui --daemon`). When cycling back to a hardware effect (Static, Breathe, Rainbow), the daemon automatically yields and terminates.
- **Bidirectional Live Synchronization:** Hardware brightness and native Aura mode are authoritative. Shortcut commands and TUI edits share an atomic state file and serialized read-modify-write operations. A running TUI imports shortcut changes on its next tick and polls actual hardware on a 500 ms cadence. Compatible saved software effects are preserved, paused at brightness Off, and resumed when brightness increases. Native mode changes discard incompatible software effects. No new resident service is required.

**Context-sensitive RGB controls:** Preset, picker and hex commands are shown only for color-configurable modes. Automatic spectrum, screen, theme and telemetry effects do not expose manual palette controls. The footer and help reflect the selected mode and supported device controls.

### Window Manager Keybinding Recipes

#### Sway & i3 (`~/.config/sway/config` or `~/.config/i3/config`)

```swayconfig
# Hardware laptop keys
bindsym XF86Launch4 exec --no-startup-id rogtui aura next-mode
bindsym Shift+XF86Launch4 exec --no-startup-id rogtui aura next-preset
bindsym XF86KbdBrightnessUp exec --no-startup-id rogtui aura brightness up
bindsym XF86KbdBrightnessDown exec --no-startup-id rogtui aura brightness down

# Universal chords (Super + Alt)
bindsym $mod+Mod1+m exec --no-startup-id rogtui aura next-mode
bindsym $mod+Mod1+Shift+m exec --no-startup-id rogtui aura prev-mode
bindsym $mod+Mod1+p exec --no-startup-id rogtui aura next-preset
bindsym $mod+Mod1+Shift+p exec --no-startup-id rogtui aura prev-preset
bindsym $mod+Mod1+b exec --no-startup-id rogtui aura toggle
```

#### Hyprland (`~/.config/hypr/hyprland.conf`)

```ini
# Hardware laptop keys
bind = , XF86Launch4, exec, rogtui aura next-mode
bind = SHIFT, XF86Launch4, exec, rogtui aura next-preset
bind = , XF86KbdBrightnessUp, exec, rogtui aura brightness up
bind = , XF86KbdBrightnessDown, exec, rogtui aura brightness down

# Universal chords (Super + Alt)
bind = SUPER ALT, M, exec, rogtui aura next-mode
bind = SUPER ALT SHIFT, M, exec, rogtui aura prev-mode
bind = SUPER ALT, P, exec, rogtui aura next-preset
bind = SUPER ALT SHIFT, P, exec, rogtui aura prev-preset
bind = SUPER ALT, B, exec, rogtui aura toggle
```

#### xremap (`~/.config/xremap/config.yml`)

```yaml
keymap:
  - name: Rogtui Aura Controls
    remap:
      Super-Alt-m: { launch: ["rogtui", "aura", "next-mode"] }
      Super-Alt-p: { launch: ["rogtui", "aura", "next-preset"] }
      Super-Alt-b: { launch: ["rogtui", "aura", "toggle"] }
```

---

## Background Daemon

Software RGB animations, reactive microphone meters, and ambient screen sync can run headlessly after closing the UI:

- **Launch background daemon:** `rogtui --daemon`
- **Stop background daemon:** `rogtui-close` or `pkill -f "rogtui --daemon"`
- **Resource overhead:** Resource use depends on the selected effect and hardware; see the performance documentation.

---

## Hardware Compatibility

`rogtui` supports all ASUS laptops supported by the Linux kernel ASUS WMI drivers and the `asus-linux.org` daemon stack:

- **ROG Zephyrus:** G14, G15, G16, M16, Duo 15/16
- **ROG Strix / SCAR:** Strix G15-G18, SCAR 15-18
- **TUF Gaming:** A15, A16, F15, F16, Dash series (FA506, FA507, FX506, FX507, FX607, FX608)
- **ROG Flow & Handhelds:** X13, X16, Z13, ROG Ally, ROG Ally X

### Requirements
- Linux kernel 6.1+ with `asus_wmi` module
- `asusd` v6.5.0+ (`systemctl is-active asusd`)
- `supergfxd` v5.2.7+ (for GPU switching)

---

## GPU telemetry memory policy

By default, GPU telemetry loads NVIDIA NVML only for a needed sample and releases
it afterwards. Cached samples retain the existing three-second refresh interval.
The library is not initialized for capability discovery or non-GPU telemetry.

For lower sampling overhead while actively monitoring, use:

```sh
ROGTUI_NVML_RESIDENT=1 rogtui
```

This optional policy retains NVML while GPU measurements are required and releases
it when leaving GPU-monitoring views. It does not add a daemon or alter GPU mode.
See [performance measurements](docs/telemetry-performance.md) for the RAM/CPU
trade-off on the tested TUF F16.

## Documentation

- [Hardware capability discovery and ROG simulation](docs/hardware-capabilities.md)

- [Telemetry and rendering performance](docs/telemetry-performance.md): reproducible benchmarks and measurement limits.

For technical specifications, D-Bus interfaces, and architecture deep-dives:
- [`docs/rogtui-hardware-control.md`](docs/rogtui-hardware-control.md): Hardware control architecture and Aura algorithms.
- [`docs/asusctl-architecture-and-effects.md`](docs/asusctl-architecture-and-effects.md): Complete D-Bus endpoints and sysfs telemetry.
- [`docs/parity.md`](docs/parity.md): Feature parity comparison with Armoury Crate and G-Helper.

---

## License

Licensed under either of Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or MIT license ([LICENSE-MIT](LICENSE-MIT)) at your option.
