use rogtui::backend::types::SoftwareEffect;
use rogtui::backend::Backend;
use rogtui::{app, backend, handler, ui};

use std::env;
use std::io::{self, stdout};
use std::time::Duration;

use crossterm::{
    event::{Event, EventStream},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures_lite::StreamExt;
use ratatui::{backend::CrosstermBackend, Terminal};

use app::{ActiveTab, AppState};
use backend::mock::MockBackend;
use backend::real::RealBackend;
use ui::theme::Theme;

fn print_usage() {
    println!("rogtui - Minimal, fast hardware control center for ASUS ROG & TUF laptops");
    println!();
    println!("Usage: rogtui [OPTIONS] [COMMAND]");
    println!();
    println!("Commands:");
    println!(
        "  probe-modes    Sweep keyboard RGB modes 0-12 interactively to audit physical presets"
    );
    println!("  aura <action>  Control RGB lighting directly (ideal for WM/DE keybindings)");
    println!("      next-mode      Cycle to next RGB effect / mode");
    println!("      prev-mode      Cycle to previous RGB effect / mode");
    println!("      next-preset    Cycle to next RGB color preset");
    println!("      prev-preset    Cycle to previous RGB color preset");
    println!("      toggle         Toggle keyboard backlight on/off");
    println!("      brightness <+|-|0-3> Adjust keyboard backlight brightness");
    println!("      status         Print current RGB mode, preset, and brightness");
    println!();
    println!("Options:");
    println!("  --check       Validate system support, daemons, and exit with diagnostic report");
    println!("  --mock        Run with simulated mock hardware (for testing without daemons)");
    println!("  --mock-rog    Simulate optional ROG lid controls without hardware access");
    println!("  --capabilities Print detected ASUS interfaces and supported controls");
    println!("  --no-color    Disable ANSI color sequences (monochrome mode)");
    println!("  --ascii       Use pure ASCII box-drawing characters");
    println!("  --daemon      Run active software RGB effect headless in background");
    println!("  --close, -c   Stop persistent background RGB daemon and reset keyboard");
    println!("  -h, --help    Display this help message");
    println!("  -v, -V, --version Display version information");
}

async fn run_check() -> anyhow::Result<()> {
    println!("rogtui System Compatibility Audit");
    println!("─────────────────────────────────");

    let model = ui::system::detect_model();
    println!("  [OK] Model: {}", model);

    let kernel = ui::system::detect_kernel();
    println!("  [OK] Kernel: {}", kernel);

    let session = ui::system::detect_session();
    println!("  [OK] Session: {}", session);

    let mut all_ok = true;

    // Check system D-Bus
    let dbus_res = zbus::Connection::system().await;
    match &dbus_res {
        Ok(conn) => {
            println!("  [OK] D-Bus: system bus connected");

            // Check asusd
            let asusd_reply = conn
                .call_method(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    Some("org.freedesktop.DBus"),
                    "GetNameOwner",
                    &("xyz.ljones.Asusd",),
                )
                .await;
            if asusd_reply.is_ok() {
                println!("  [OK] asusd: running (active)");
            } else {
                println!(
                    "  [WARN] asusd: not detected on D-Bus (may need: sudo systemctl start asusd)"
                );
            }

            // Check supergfxd
            let supergfxd_reply = conn
                .call_method(
                    Some("org.freedesktop.DBus"),
                    "/org/freedesktop/DBus",
                    Some("org.freedesktop.DBus"),
                    "GetNameOwner",
                    &("org.supergfxctl.Daemon",),
                )
                .await;
            if supergfxd_reply.is_ok() {
                println!("  [OK] supergfxd: running (active)");
            } else {
                println!("  [WARN] supergfxd: not detected on D-Bus (optional for GPU switching)");
            }
        }
        Err(e) => {
            println!("  [FAIL] D-Bus: unable to connect to system bus: {e}");
            all_ok = false;
        }
    }

    // Check ASUS sysfs
    let asus_wmi = std::path::Path::new("/sys/devices/platform/asus-nb-wmi");
    if asus_wmi.exists() {
        println!("  [OK] Hardware: asus-nb-wmi platform driver loaded");
    } else {
        println!("  [INFO] Hardware: asus-nb-wmi not found (generic laptop mode)");
    }

    println!();
    if all_ok {
        println!("All checks passed. System is compatible with rogtui.");
        Ok(())
    } else {
        println!("Compatibility checks failed. See diagnostics above.");
        std::process::exit(1);
    }
}

async fn run_aura_cli(subargs: &[String]) -> anyhow::Result<()> {
    let _rgb_command = rogtui::daemon::lock_rgb_command().await?;
    let backend = match RealBackend::connect().await {
        Ok(b) => b,
        Err(e) => {
            eprintln!("[error] Failed to connect to ASUS hardware backend: {e}");
            std::process::exit(1);
        }
    };
    let mut app = AppState::new_with_gpu_metrics(backend, false).await?;
    anyhow::ensure!(
        app.capabilities.aura_path.is_some(),
        "No supported keyboard lighting device"
    );
    let saved = rogtui::daemon::load_state();
    rogtui::daemon::reconcile_rgb(&mut app, saved.as_ref()).await?;

    let is_ui_active = rogtui::daemon::is_ui_running();
    let cmd = if subargs[0] == "aura" || subargs[0] == "rgb" {
        subargs.get(1).map(|s| s.as_str()).unwrap_or("status")
    } else {
        subargs[0].as_str()
    };

    match cmd {
        "next-mode" | "next-effect" | "next" => rogtui::handler::cycle_aura_mode(&mut app, 1).await,
        "prev-mode" | "prev-effect" | "prev" => {
            rogtui::handler::cycle_aura_mode(&mut app, -1).await
        }
        "next-preset" | "prev-preset" => {
            anyhow::ensure!(
                ui::aura::supports_custom_color(&app),
                "Current RGB mode has no configurable color preset"
            );
            rogtui::handler::cycle_aura_preset(&mut app, if cmd == "next-preset" { 1 } else { -1 })
                .await;
        }
        "toggle" | "toggle-rgb" => {
            let next_b = if app.aura_brightness == 0 {
                app.capabilities
                    .aura_brightness
                    .iter()
                    .copied()
                    .max()
                    .unwrap_or(0)
            } else {
                0
            };
            rogtui::handler::set_aura_brightness(&mut app, next_b).await;
        }
        "brightness" => match subargs.get(2).map(|s| s.as_str()) {
            Some("up" | "+") => rogtui::handler::cycle_aura_brightness(&mut app, 1).await,
            Some("down" | "-") => rogtui::handler::cycle_aura_brightness(&mut app, -1).await,
            Some("off" | "0") => rogtui::handler::set_aura_brightness(&mut app, 0).await,
            Some("low" | "1") => rogtui::handler::set_aura_brightness(&mut app, 1).await,
            Some("med" | "2") => rogtui::handler::set_aura_brightness(&mut app, 2).await,
            Some("high" | "3") => rogtui::handler::set_aura_brightness(&mut app, 3).await,
            _ => anyhow::bail!("Use brightness up/down or 0-3"),
        },
        "status" => {
            let mode_name = match app.active_software_effect {
                rogtui::backend::types::SoftwareEffect::None => match app.aura_mode {
                    1 => "Breathe",
                    2 => "Rainbow",
                    10 => "Pulse",
                    _ => "Static",
                },
                e => e.label(),
            };
            let preset = if ui::aura::supports_custom_color(&app) {
                format!(
                    " | Preset = {}",
                    ui::aura::get_active_preset_name(app.aura_data.color1)
                )
            } else {
                String::new()
            };
            let b_names = ["Off", "Low", "Med", "High"];
            let b_str = b_names[app.aura_brightness.clamp(0, 3) as usize];
            println!("Aura Lighting: Mode = {mode_name}{preset} | Brightness = {b_str}");
            return Ok(());
        }
        other => {
            eprintln!("[error] Unknown aura command '{other}'. Available: next-mode, prev-mode, next-preset, prev-preset, toggle, brightness, status");
            std::process::exit(1);
        }
    }

    if let Some((msg, error, _)) = &app.status_message {
        if *error {
            anyhow::bail!("{msg}");
        }
        println!("[ok] {msg}");
    }
    // Also repair a stale saved brightness when a command is already at a
    // boundary, and notify the running UI even for an external mode change.
    rogtui::daemon::save_state(&app)?;
    if !is_ui_active {
        if app.active_software_effect != SoftwareEffect::None && app.aura_brightness > 0 {
            if rogtui::daemon::is_daemon_running().is_none() {
                rogtui::daemon::spawn_daemon_process();
            }
        } else {
            let _ = rogtui::daemon::stop_daemon();
        }
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return Ok(());
    }
    if args
        .iter()
        .any(|a| a == "-v" || a == "-V" || a == "--version")
    {
        println!("rogtui v{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--ascii") {
        env::set_var("ROGTUI_ASCII", "1");
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    if args
        .iter()
        .any(|a| a == "--close" || a == "-c" || a == "close")
    {
        let stopped = rogtui::daemon::stop_daemon().unwrap_or(false);
        rt.block_on(async {
            if let Ok(backend) = RealBackend::connect().await {
                let _ = backend
                    .write_volatile_rgb(rogtui::backend::types::RgbColor::new(0, 0, 0))
                    .await;
            }
        });
        if stopped {
            println!("[ok] Persistent background RGB daemon stopped. Keyboard lighting reset.");
        } else {
            println!("[ok] No background RGB daemon was running.");
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--daemon") {
        return rt.block_on(rogtui::daemon::run_daemon());
    }

    if args.iter().any(|a| a == "--capabilities") {
        return rt.block_on(async {
            let caps = if args.iter().any(|a| a == "--mock-rog") {
                rogtui::backend::capabilities::HardwareCapabilities::mock_rog()
            } else if args.iter().any(|a| a == "--mock") {
                rogtui::backend::capabilities::HardwareCapabilities::mock()
            } else {
                use rogtui::backend::Backend;
                RealBackend::connect()
                    .await?
                    .hardware_capabilities()
                    .await?
            };
            print!("{}", caps.report());
            Ok(())
        });
    }
    if args.iter().any(|a| a == "--check") {
        return rt.block_on(run_check());
    }
    if args.iter().any(|a| a == "probe-modes") {
        return rt.block_on(rogtui::probe::run_probe());
    }
    if args.len() > 1
        && (args[1] == "aura"
            || args[1] == "rgb"
            || args[1] == "next-effect"
            || args[1] == "prev-effect"
            || args[1] == "next-preset"
            || args[1] == "prev-preset"
            || args[1] == "toggle-rgb")
    {
        return rt.block_on(run_aura_cli(&args[1..]));
    }

    let mock_rog = args.iter().any(|a| a == "--mock-rog");
    let use_mock = mock_rog || args.iter().any(|a| a == "--mock");
    let no_color = args.iter().any(|a| a == "--no-color");

    rt.block_on(async move {
        if use_mock {
            let backend = if mock_rog {
                MockBackend::with_capabilities(
                    rogtui::backend::capabilities::HardwareCapabilities::mock_rog(),
                )
            } else {
                MockBackend::new()
            };
            run_app(backend, no_color).await
        } else {
            match RealBackend::connect().await {
                Ok(backend) => run_app(backend, no_color).await,
                Err(err) => {
                    eprintln!(
                        "Error: Unable to connect to system DBus services (asusd / supergfxd):"
                    );
                    eprintln!("  {err}");
                    eprintln!();
                    eprintln!("Troubleshooting:");
                    eprintln!("  1. Ensure asusd is active: sudo systemctl status asusd");
                    eprintln!("  2. Ensure supergfxd is active: sudo systemctl status supergfxd");
                    eprintln!(
                        "  3. To test the interface without hardware daemons, pass: rogtui --mock"
                    );
                    std::process::exit(1);
                }
            }
        }
    })
}

// Drop restores the terminal even if setup or app initialization returns an error.
struct TerminalSession;
impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}

async fn run_app<B: backend::Backend>(backend: B, no_color: bool) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let _session = TerminalSession;
    let mut out = stdout();
    execute!(out, EnterAlternateScreen, crossterm::cursor::Hide)?;
    let term_backend = CrosstermBackend::new(out);
    let mut terminal = Terminal::new(term_backend)?;
    terminal.clear()?;

    let persistent = backend.persists_user_state();
    if persistent {
        let _ = rogtui::daemon::register_ui_process();
    }
    let result = app_loop(&mut terminal, backend, no_color).await;
    if persistent {
        rogtui::daemon::unregister_ui_process();
        if let Ok(keep_effect) = &result {
            if *keep_effect {
                rogtui::daemon::spawn_daemon_process();
            } else {
                let _ = rogtui::daemon::stop_daemon();
            }
        }
    }
    result.map(|_| ())
}

async fn app_loop<B: backend::Backend>(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    backend: B,
    no_color: bool,
) -> anyhow::Result<bool> {
    let persistent = backend.persists_user_state();
    let mut app = AppState::new(backend).await?;
    if no_color {
        app.theme = Theme::monochrome();
    }

    // Restore software intent only when compatible with real hardware.
    let mut rgb_readable = true;
    if persistent {
        let saved = rogtui::daemon::load_state();
        if let Err(e) = rogtui::daemon::reconcile_rgb(&mut app, saved.as_ref()).await {
            rgb_readable = false;
            app.set_status(format!("RGB readback unavailable: {e}"), true);
        }
    }
    if persistent && rogtui::daemon::is_daemon_running().is_some() {
        let _ = rogtui::daemon::stop_daemon();
    }

    let mut event_reader = EventStream::new();
    let mut next_tick = tokio::time::Instant::now();

    // AppState already fetched the initial snapshot; don't immediately repeat it.
    let mut last_sensor_time = std::time::Instant::now();
    let mut last_effect_time = std::time::Instant::now() - Duration::from_secs(5);
    let mut last_draw_time = std::time::Instant::now() - Duration::from_secs(5);
    let mut last_rgb_read = std::time::Instant::now();
    let mut last_known_state_mtime = persistent
        .then(rogtui::daemon::get_state_file_mtime)
        .flatten();

    // Initial draw
    terminal.draw(|f| ui::render_ui(f, &app))?;

    while !app.should_quit {
        tokio::select! {
            maybe_event = event_reader.next() => {
                match maybe_event {
                    Some(Ok(Event::Key(key))) => {
                        // Serialize RGB edits with external shortcut commands.
                        let rgb_edit = persistent && app.current_tab == ActiveTab::Aura;
                        let guard = if rgb_edit {
                            match rogtui::daemon::lock_rgb_command().await {
                                Ok(guard) => Some(guard),
                                Err(e) => {
                                    app.set_status(format!("RGB sync: {e}"), true);
                                    terminal.draw(|f| ui::render_ui(f, &app))?;
                                    continue;
                                }
                            }
                        } else { None };
                        if persistent {
                            let mtime = rogtui::daemon::get_state_file_mtime();
                            if mtime != last_known_state_mtime || rgb_edit {
                                let saved = if mtime != last_known_state_mtime { rogtui::daemon::load_state() } else { None };
                                rgb_readable = rogtui::daemon::reconcile_rgb(&mut app, saved.as_ref()).await.is_ok();
                                if rgb_readable {
                                    last_known_state_mtime = mtime;
                                    last_rgb_read = std::time::Instant::now();
                                }
                            }
                        }
                        if !rgb_edit || rgb_readable || matches!(key.code, crossterm::event::KeyCode::Char('q') | crossterm::event::KeyCode::Esc) {
                            handler::handle_key_event(&mut app, key).await;
                            if app.current_tab == ActiveTab::Aura { ui::aura::normalize_rgb_controls(&mut app); }
                        } else {
                            app.set_status("RGB hardware readback unavailable", true);
                        }
                        drop(guard);
                        // Selecting a fast effect must not wait for an idle deadline.
                        next_tick = next_tick.min(tokio::time::Instant::now() + app.active_software_effect.ui_poll_interval(app.aura_brightness));
                        terminal.draw(|f| ui::render_ui(f, &app))?;
                        last_draw_time = std::time::Instant::now();
                    }
                    Some(Ok(Event::Resize(_, _))) => {
                        terminal.draw(|f| ui::render_ui(f, &app))?;
                        last_draw_time = std::time::Instant::now();
                    }
                    Some(Err(_)) => break,
                    None => break,
                    _ => {}
                }
            }
            _ = tokio::time::sleep_until(next_tick) => {
                let now = std::time::Instant::now();
                let had_expired = app.clear_expired_messages();

                // External hardware changes need not touch rgb_state.toml.
                let mut did_sync_external_rgb = false;
                if persistent && app.capabilities.aura_path.is_some() {
                    let mtime = rogtui::daemon::get_state_file_mtime();
                    if mtime != last_known_state_mtime || now.duration_since(last_rgb_read) >= Duration::from_millis(500) {
                        last_rgb_read = now;
                        let saved = if mtime != last_known_state_mtime { rogtui::daemon::load_state() } else { None };
                        match rogtui::daemon::reconcile_rgb(&mut app, saved.as_ref()).await {
                            Ok(changed) => {
                                rgb_readable = true;
                                last_known_state_mtime = mtime;
                                did_sync_external_rgb = changed;
                            }
                            Err(_) => {
                                // Keep the last confirmed snapshot; do not
                                // write stale software colors this tick.
                                rgb_readable = false;
                                app.audio_service.stop();
                                app.ambient_service.stop();
                            }
                        }
                    }
                }

                let needs_sensors = app.current_tab.needs_sensor_refresh(
                    app.active_software_effect,
                    app.is_logging_metrics,
                );

                let gpu_metrics = app.current_tab.needs_gpu_metrics(app.active_software_effect, app.is_logging_metrics);
                if !gpu_metrics {
                    app.backend.release_gpu_telemetry();
                }
                let mut did_refresh_sensors = false;
                if needs_sensors && now.duration_since(last_sensor_time) >= Duration::from_millis(1000) {
                    app.refresh_sensors_with_gpu(gpu_metrics).await;
                    last_sensor_time = now;
                    did_refresh_sensors = true;
                    if app.is_logging_metrics {
                        app.log_metrics_sample();
                    }
                }

                // Hot reload dynamic theme from colors.sh
                let did_reload_theme = if !no_color {
                    let reloaded = app.check_and_reload_system_theme();
                    let is_dynamic_active = app.active_software_effect == SoftwareEffect::ThemeSync
                        || app.aura_data.color1 == rogtui::ui::aura::SENTINEL_DYNAMIC_THEME;
                    if rgb_readable && reloaded && is_dynamic_active {
                        app.apply_software_effect().await;
                    }
                    reloaded
                } else {
                    false
                };

                let effect_interval = app.active_software_effect.frame_interval();

                let mut did_apply_effect = false;
                if rgb_readable && app.aura_brightness > 0 && app.active_software_effect != SoftwareEffect::None && (app.active_software_effect.is_animated() || now.duration_since(last_effect_time) >= effect_interval) {
                    app.apply_software_effect().await;
                    last_effect_time = now;
                    did_apply_effect = true;
                }

                let did_power_transition = app.check_and_apply_power_state_transition().await;

                let should_redraw = did_sync_external_rgb
                    || did_refresh_sensors
                    || had_expired
                    || did_reload_theme
                    || did_power_transition
                    || (did_apply_effect && matches!(app.current_tab, ActiveTab::Aura) && now.duration_since(last_draw_time) >= Duration::from_millis(70));

                if should_redraw {
                    terminal.draw(|f| ui::render_ui(f, &app))?;
                    last_draw_time = now;
                }
                let interval = app.active_software_effect.ui_poll_interval(app.aura_brightness);
                let deadline = next_tick + interval;
                next_tick = if deadline > tokio::time::Instant::now() { deadline } else { tokio::time::Instant::now() + interval };
            }
        }
    }

    // Never persist a stale hardware snapshot over a recent shortcut.
    if persistent {
        if let Ok(_guard) = rogtui::daemon::lock_rgb_command().await {
            let mtime = rogtui::daemon::get_state_file_mtime();
            let saved = if mtime != last_known_state_mtime {
                rogtui::daemon::load_state()
            } else {
                None
            };
            rgb_readable = rogtui::daemon::reconcile_rgb(&mut app, saved.as_ref())
                .await
                .is_ok();
            if rgb_readable {
                let _ = rogtui::daemon::save_state(&app);
            }
        } else {
            rgb_readable = false;
        }
    }

    // Workers are dropped before run_app hands off to a headless daemon.
    Ok(rgb_readable
        && app.active_software_effect != SoftwareEffect::None
        && app.aura_brightness > 0)
}
