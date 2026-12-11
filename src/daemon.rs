use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::app::AppState;
use crate::backend::real::RealBackend;
use crate::backend::types::{RgbColor, SoftwareEffect};
use crate::backend::Backend;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RgbDaemonState {
    pub effect: SoftwareEffect,
    #[serde(default)]
    pub aura_mode: u32,
    pub brightness: u32,
    pub speed: String,
    pub color1: RgbColor,
    pub color2: RgbColor,
    pub voice_sensitivity: u8,
    #[serde(default)]
    pub updated_at_ms: u64,
}

pub fn get_state_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".local/state/rogtui")
    } else {
        PathBuf::from("/tmp/rogtui")
    }
}

pub fn get_state_file_path() -> PathBuf {
    get_state_dir().join("rgb_state.toml")
}

pub fn get_pid_file_path() -> PathBuf {
    get_state_dir().join("rgb_daemon.pid")
}

pub fn get_ui_pid_file_path() -> PathBuf {
    get_state_dir().join("rogtui_ui.pid")
}

pub fn register_ui_process() -> Result<()> {
    let dir = get_state_dir();
    let _ = fs::create_dir_all(&dir);
    let my_pid = std::process::id();
    fs::write(get_ui_pid_file_path(), my_pid.to_string())?;
    Ok(())
}

pub fn unregister_ui_process() {
    let _ = fs::remove_file(get_ui_pid_file_path());
}

pub fn is_ui_running() -> bool {
    let pid_file = get_ui_pid_file_path();
    if let Ok(content) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = content.trim().parse::<u32>() {
            if pid != std::process::id() {
                let proc_path = PathBuf::from(format!("/proc/{pid}"));
                if proc_path.exists() {
                    return true;
                }
            }
        }
    }
    false
}

/// Serialize shortcut read-modify-write operations, without a resident service.
pub async fn lock_rgb_command() -> Result<fs::File> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = get_state_dir();
    fs::create_dir_all(&dir)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join("rgb_command.lock"))?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    loop {
        // SAFETY: file owns the valid descriptor until the guard is dropped.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(file);
        }
        let err = std::io::Error::last_os_error();
        if err.kind() != std::io::ErrorKind::WouldBlock
            && err.kind() != std::io::ErrorKind::Interrupted
        {
            return Err(err.into());
        }
        anyhow::ensure!(
            tokio::time::Instant::now() < deadline,
            "RGB command is busy"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

pub fn get_state_file_mtime() -> Option<std::time::SystemTime> {
    fs::metadata(get_state_file_path())
        .ok()
        .and_then(|m| m.modified().ok())
}

pub fn is_daemon_running() -> Option<u32> {
    let pid_file = get_pid_file_path();
    if let Ok(content) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = content.trim().parse::<u32>() {
            let proc_path = PathBuf::from(format!("/proc/{pid}"));
            if proc_path.exists() {
                return Some(pid);
            }
        }
    }
    None
}

pub fn stop_daemon() -> Result<bool> {
    if let Some(pid) = is_daemon_running() {
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
        std::thread::sleep(Duration::from_millis(60));
        let _ = fs::remove_file(get_pid_file_path());
        Ok(true)
    } else {
        let _ = fs::remove_file(get_pid_file_path());
        Ok(false)
    }
}

pub fn save_state<B: crate::backend::Backend>(app: &AppState<B>) -> Result<()> {
    if !app.backend.persists_user_state() {
        return Ok(());
    }
    save_state_at(app, &get_state_file_path())
}

pub fn save_state_at<B: crate::backend::Backend>(
    app: &AppState<B>,
    path: &std::path::Path,
) -> Result<()> {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let state = RgbDaemonState {
        effect: app.active_software_effect,
        aura_mode: app.aura_mode,
        brightness: app.aura_brightness,
        speed: app.aura_data.speed.clone(),
        color1: app.aura_data.color1,
        color2: app.aura_data.color2,
        voice_sensitivity: app.voice_sensitivity,
        updated_at_ms: now_ms,
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let serialized = toml::to_string(&state).context("Failed to serialize RGB daemon state")?;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!(
        "tmp.{}.{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = file
        .write_all(serialized.as_bytes())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result?;
    Ok(())
}

pub fn load_state() -> Option<RgbDaemonState> {
    load_state_at(&get_state_file_path())
}

pub fn load_state_at(path: &std::path::Path) -> Option<RgbDaemonState> {
    if let Ok(content) = fs::read_to_string(path) {
        toml::from_str(&content).ok()
    } else {
        None
    }
}

/// Reconcile the persisted software intent with the actual firmware state.
/// Hardware brightness and native mode are authoritative; a saved software
/// effect is meaningful only while its underlying firmware mode is Static.
/// This is read-only with respect to hardware and never starts capture.
pub async fn reconcile_rgb<B: Backend>(
    app: &mut AppState<B>,
    saved: Option<&RgbDaemonState>,
) -> Result<bool> {
    if app.capabilities.aura_path.is_none() {
        return Ok(false);
    }
    let brightness = app.backend.get_aura_brightness().await?;
    let mode = app.backend.get_aura_mode().await?;
    let before = (
        app.aura_brightness,
        app.aura_mode,
        app.active_software_effect,
        app.aura_data.clone(),
        app.voice_sensitivity,
    );
    let hardware_data = app
        .backend
        .get_aura_mode_data()
        .await
        .ok()
        .filter(|d| d.mode == mode);
    let data_changed = hardware_data
        .as_ref()
        .is_some_and(|d| Some(d) != app.observed_aura_data.as_ref());
    if let Some(data) = &hardware_data {
        app.observed_aura_data = Some(data.clone());
    }
    let mode_changed = mode != app.aura_mode;
    app.aura_brightness = brightness;
    app.aura_mode = mode;
    app.aura_data.mode = mode;

    let compatible =
        saved.filter(|s| s.aura_mode == mode && (s.effect == SoftwareEffect::None || mode == 0));
    if let Some(state) = compatible {
        app.active_software_effect = state.effect;
        app.voice_sensitivity = state.voice_sensitivity;
        // Static software/volatile RGB colors may not be reflected in asusd.
        if mode == 0 {
            app.aura_data.speed = state.speed.clone();
            app.aura_data.color1 = state.color1;
            app.aura_data.color2 = state.color2;
        } else if let Some(data) = hardware_data.clone() {
            app.aura_data = data;
        }
    } else if mode_changed || saved.is_some() || mode != 0 {
        app.active_software_effect = SoftwareEffect::None;
        if let Some(data) = hardware_data.clone() {
            app.aura_data = data;
        }
    } else if app.active_software_effect == SoftwareEffect::None && data_changed {
        if let Some(data) = hardware_data {
            app.aura_data = data;
        }
    }

    app.user_custom_color = app.aura_data.color1 != crate::ui::aura::SENTINEL_DYNAMIC_THEME
        && app.aura_data.color1 != crate::ui::aura::SENTINEL_SPECTRUM_CYCLE;
    app.saved_software_effect =
        if brightness == 0 && app.active_software_effect != SoftwareEffect::None {
            Some(app.active_software_effect)
        } else {
            None
        };
    let changed = before
        != (
            app.aura_brightness,
            app.aura_mode,
            app.active_software_effect,
            app.aura_data.clone(),
            app.voice_sensitivity,
        );
    if changed {
        if before.1 != app.aura_mode || before.2 != app.active_software_effect {
            app.show_color_picker_modal = false;
            app.hex_input_buffer = None;
        }
        app.last_effect_color = None;
        if brightness == 0
            || before.2 != app.active_software_effect
            || app.active_software_effect == SoftwareEffect::None
        {
            app.audio_service.stop();
            app.ambient_service.stop();
        }
        if brightness == 0 && (1..=8).contains(&app.aura_selected_field) {
            app.aura_selected_field = 0;
        }
    }
    crate::ui::aura::normalize_rgb_controls(app);
    Ok(changed)
}

pub fn spawn_daemon_process() {
    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rogtui"));
    let _ = std::process::Command::new(current_exe)
        .arg("--daemon")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Run headless RGB daemon loop
pub async fn run_daemon() -> Result<()> {
    // If another daemon is already running, stop it first
    if let Some(pid) = is_daemon_running() {
        if pid != std::process::id() {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGTERM);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    let state = match load_state() {
        Some(s) => s,
        None => return Ok(()),
    };

    if state.effect == SoftwareEffect::None {
        return Ok(());
    }

    // Write own PID
    let dir = get_state_dir();
    let _ = fs::create_dir_all(&dir);
    let my_pid = std::process::id();
    fs::write(get_pid_file_path(), my_pid.to_string())?;

    let backend = RealBackend::connect().await?;
    let mut app =
        AppState::new_with_gpu_metrics(backend, state.effect == SoftwareEffect::Heatmap).await?;

    if let Err(e) = reconcile_rgb(&mut app, Some(&state)).await {
        let _ = fs::remove_file(get_pid_file_path());
        return Err(e);
    }
    if app.active_software_effect == SoftwareEffect::None || app.aura_brightness == 0 {
        let _ = fs::remove_file(get_pid_file_path());
        return Ok(());
    }

    let mut ticker = tokio::time::interval(app.active_software_effect.frame_interval());
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut last_sensor_time = std::time::Instant::now() - Duration::from_secs(5);
    let mut last_state_mtime = get_state_file_mtime();
    let mut last_rgb_read = std::time::Instant::now();

    use tokio::signal::unix::{signal, SignalKind};
    let mut sigterm = signal(SignalKind::terminate())?;
    let mut sigint = signal(SignalKind::interrupt())?;

    loop {
        tokio::select! {
            _ = sigterm.recv() => break,
            _ = sigint.recv() => break,
            _ = ticker.tick() => {
                // If interactive UI is active, yield immediately to avoid GPU/LED contention
                if is_ui_running() {
                    break;
                }

                // Read hardware on a bounded cadence, or immediately when
                // a shortcut has atomically replaced the state file.
                let now = std::time::Instant::now();
                let mtime = get_state_file_mtime();
                if mtime != last_state_mtime || now.duration_since(last_rgb_read) >= Duration::from_millis(500) {
                    let saved = if mtime != last_state_mtime { load_state() } else { None };
                    let effect = app.active_software_effect;
                    last_rgb_read = now;
                    if reconcile_rgb(&mut app, saved.as_ref()).await.is_err() {
                        // Do not keep writing RGB when the hardware is unreadable.
                        break;
                    }
                    last_state_mtime = mtime;
                    if app.active_software_effect == SoftwareEffect::None || app.aura_brightness == 0 { break; }
                    if effect != app.active_software_effect {
                        ticker = tokio::time::interval(app.active_software_effect.frame_interval());
                        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                    }
                }
                let needs_sensors = app.active_software_effect.needs_sensor_refresh();
                let gpu_metrics = app.active_software_effect == SoftwareEffect::Heatmap;
                if !gpu_metrics { app.backend.release_gpu_telemetry(); }

                if needs_sensors && now.duration_since(last_sensor_time) >= Duration::from_millis(1000) {
                    app.refresh_sensors_with_gpu(gpu_metrics).await;
                    last_sensor_time = now;
                }

                let is_dynamic_theme = app.active_software_effect == SoftwareEffect::ThemeSync
                    || app.aura_data.color1 == crate::ui::aura::SENTINEL_DYNAMIC_THEME;

                if is_dynamic_theme {
                    let reloaded = app.check_and_reload_system_theme();
                    if reloaded {
                        app.apply_software_effect().await;
                    }
                }

                app.apply_software_effect().await;
            }
        }
    }

    let _ = fs::remove_file(get_pid_file_path());
    Ok(())
}
