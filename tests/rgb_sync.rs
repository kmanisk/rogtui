use rogtui::{
    app::AppState,
    backend::{
        mock::MockBackend,
        types::{RgbColor, SoftwareEffect},
        Backend,
    },
    daemon::{reconcile_rgb, RgbDaemonState},
    handler::{cycle_aura_brightness, cycle_aura_mode, set_aura_brightness},
};

fn saved(effect: SoftwareEffect, mode: u32, brightness: u32) -> RgbDaemonState {
    RgbDaemonState {
        effect,
        aura_mode: mode,
        brightness,
        speed: "High".into(),
        color1: RgbColor::new(255, 0, 128),
        color2: RgbColor::new(0, 0, 255),
        voice_sensitivity: 75,
        updated_at_ms: 1,
    }
}

#[tokio::test]
async fn saved_off_does_not_override_actual_high_and_native_mode() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.backend.set_aura_brightness(3).await.unwrap();
    let stale = saved(SoftwareEffect::ColorCycle, 0, 0);
    reconcile_rgb(&mut app, Some(&stale)).await.unwrap();
    assert_eq!(app.aura_brightness, 3);
    assert_eq!(app.active_software_effect, SoftwareEffect::ColorCycle);
    cycle_aura_brightness(&mut app, -1).await;
    assert_eq!(app.backend.get_aura_brightness().await.unwrap(), 2);
    assert_eq!(app.aura_brightness, 2);
    cycle_aura_brightness(&mut app, 1).await;
    assert_eq!(app.aura_brightness, 3);
    cycle_aura_mode(&mut app, 1).await;
    assert_eq!(app.active_software_effect, SoftwareEffect::FireFlicker);
}

#[tokio::test]
async fn direct_hardware_changes_are_observed_without_saved_state() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    reconcile_rgb(&mut app, Some(&saved(SoftwareEffect::ColorCycle, 0, 3)))
        .await
        .unwrap();
    app.backend.set_aura_brightness(0).await.unwrap();
    assert!(reconcile_rgb(&mut app, None).await.unwrap());
    assert_eq!(app.aura_brightness, 0);
    assert_eq!(app.saved_software_effect, Some(SoftwareEffect::ColorCycle));
    app.backend.set_aura_brightness(1).await.unwrap();
    assert!(reconcile_rgb(&mut app, None).await.unwrap());
    assert_eq!(app.aura_brightness, 1);
    assert_eq!(app.active_software_effect, SoftwareEffect::ColorCycle);
    assert_eq!(app.saved_software_effect, None);
    app.backend.set_aura_mode(1).await.unwrap();
    assert!(reconcile_rgb(&mut app, None).await.unwrap());
    assert_eq!(app.aura_mode, 1);
    assert_eq!(app.aura_data.mode, 1);
    assert_eq!(app.active_software_effect, SoftwareEffect::None);
    // A stale saved software effect must not resurrect itself.
    reconcile_rgb(&mut app, Some(&saved(SoftwareEffect::ColorCycle, 0, 3)))
        .await
        .unwrap();
    assert_eq!(app.aura_mode, 1);
    assert_eq!(app.aura_brightness, 1);
    assert_eq!(app.active_software_effect, SoftwareEffect::None);
}

#[tokio::test]
async fn absolute_and_relative_brightness_respect_sparse_capabilities() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.capabilities.aura_brightness = vec![0, 2, 3];
    app.backend.set_aura_mode(1).await.unwrap();
    reconcile_rgb(&mut app, None).await.unwrap();
    cycle_aura_brightness(&mut app, 1).await;
    assert_eq!(app.aura_brightness, 3);
    app.backend.fail_next_write("set_aura_brightness");
    cycle_aura_brightness(&mut app, 1).await; // no redundant write at high
    assert_eq!(app.aura_brightness, 3);
    cycle_aura_brightness(&mut app, -1).await; // injected failure still pending
    assert_eq!(app.aura_brightness, 3);
    cycle_aura_brightness(&mut app, -1).await;
    assert_eq!(app.aura_brightness, 2);
    cycle_aura_brightness(&mut app, -20).await;
    assert_eq!(app.aura_brightness, 0);
    cycle_aura_brightness(&mut app, -1).await;
    assert_eq!(app.aura_brightness, 0);
    set_aura_brightness(&mut app, 3).await;
    assert_eq!(app.aura_brightness, 3);
    set_aura_brightness(&mut app, 1).await;
    assert_eq!(app.aura_brightness, 3);
    assert_eq!(app.backend.get_aura_mode().await.unwrap(), 1);
}

#[tokio::test]
async fn native_external_color_readback_is_adopted() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    let mut data = app.backend.get_aura_mode_data().await.unwrap();
    data.color1 = RgbColor::new(25, 65, 120);
    app.backend.set_aura_mode_data(&data).await.unwrap();
    assert!(reconcile_rgb(&mut app, None).await.unwrap());
    assert_eq!(app.aura_data.color1, data.color1);
    assert!(!reconcile_rgb(&mut app, None).await.unwrap());
}
