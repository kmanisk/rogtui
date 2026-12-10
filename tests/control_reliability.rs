use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rogtui::{
    app::{ActiveTab, AppState},
    backend::{mock::MockBackend, types::PlatformProfile, Backend},
    handler::handle_key_event,
};

async fn press(app: &mut AppState<MockBackend>, c: char) {
    handle_key_event(app, KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)).await;
}
fn error(app: &AppState<MockBackend>) -> bool {
    app.status_message
        .as_ref()
        .is_some_and(|(_, error, _)| *error)
}

#[tokio::test]
async fn policy_uses_only_advertised_profiles_and_handles_failed_writes() {
    use PlatformProfile::*;
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Power;
    app.power_selected_field = 1;
    app.profile_choices = vec![Quiet, Balanced];
    app.backend.set_auto_ac(false).await.unwrap();
    app.auto_ac = false;
    app.backend.fail_next_write("set_profile_ac");
    press(&mut app, 'l').await;
    assert!(!app.auto_ac && error(&app));
    assert!(!app.backend.get_auto_ac().await.unwrap());
    press(&mut app, 'l').await;
    assert!(app.auto_ac && !error(&app));
    assert_eq!(app.profile_ac, Quiet);
    app.backend.fail_next_write("set_auto_ac");
    press(&mut app, 'l').await;
    assert!(error(&app));
    assert_eq!(app.profile_ac, Balanced);
    assert_eq!(app.profile_ac, app.backend.get_profile_ac().await.unwrap());
    press(&mut app, 'l').await;
    assert!(!app.auto_ac);
}

#[tokio::test]
async fn battery_limit_failure_never_reports_success() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Power;
    app.power_selected_field = 3;
    let initial = app.charge_limit;
    app.backend.fail_next_write("set_charge_limit");
    press(&mut app, 'l').await;
    assert_eq!(app.charge_limit, initial);
    assert!(error(&app));
    press(&mut app, 'l').await;
    assert_eq!(app.charge_limit, initial + 5);
    assert_eq!(
        app.charge_limit,
        app.backend.get_charge_limit().await.unwrap()
    );
    assert!(!error(&app));
}

#[tokio::test]
async fn rejected_rgb_mode_brightness_and_power_do_not_change_ui() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Aura;
    app.aura_selected_field = 1;
    let mode = app.aura_mode;
    app.backend.fail_next_write("set_aura_mode");
    press(&mut app, 'l').await;
    assert_eq!(app.aura_mode, mode);
    assert!(error(&app));
    app.aura_selected_field = 0;
    let brightness = app.aura_brightness;
    app.backend.fail_next_write("set_aura_brightness");
    press(&mut app, 'h').await;
    assert_eq!(app.aura_brightness, brightness);
    assert!(error(&app));
    app.aura_selected_field = 9;
    let boot = app.aura_power.boot;
    app.backend.fail_next_write("set_aura_power");
    press(&mut app, 'l').await;
    assert_eq!(app.aura_power.boot, boot);
    assert!(error(&app));
}
