use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rogtui::{
    app::{ActiveTab, AppState, ConfirmAction},
    backend::{mock::MockBackend, types::PlatformProfile, Backend},
    handler::handle_key_event,
};

async fn press(app: &mut AppState<MockBackend>, code: KeyCode) {
    handle_key_event(app, KeyEvent::new(code, KeyModifiers::NONE)).await;
}

#[tokio::test]
async fn dashboard_and_power_share_bidirectional_profile_state() {
    use PlatformProfile::*;
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    for (key, expected) in [
        (KeyCode::Char('h'), Quiet),
        (KeyCode::Left, Performance),
        (KeyCode::Char('l'), Quiet),
        (KeyCode::Right, Balanced),
        (KeyCode::Enter, Performance),
        (KeyCode::Char(' '), Quiet),
        (KeyCode::Char('p'), Balanced),
        (KeyCode::Char('2'), Balanced),
        (KeyCode::Char('h'), Quiet),
        (KeyCode::Right, Balanced),
        (KeyCode::Char('1'), Balanced),
    ] {
        press(&mut app, key).await;
        assert_eq!(app.platform_profile, expected, "{key:?}");
        assert_eq!(app.backend.get_platform_profile().await.unwrap(), expected);
        assert_eq!(app.fan_curves, app.applied_fan_curves);
    }
    assert_eq!(app.current_tab, ActiveTab::Dashboard);
}

#[tokio::test]
async fn every_profile_entry_point_protects_all_staged_fan_edits() {
    use PlatformProfile::*;
    for (tab, key) in [
        (ActiveTab::Dashboard, KeyCode::Char('h')),
        (ActiveTab::Dashboard, KeyCode::Enter),
        (ActiveTab::Power, KeyCode::Char('l')),
        (ActiveTab::Power, KeyCode::Char('p')),
    ] {
        let mut app = AppState::new(MockBackend::new()).await.unwrap();
        app.current_tab = tab;
        app.power_selected_field = 0;
        // Modify a non-selected fan, too: profile switches replace all curves.
        app.fan_curves[1].points[0].pwm_percent += 1;
        let staged = app.fan_curves.clone();
        press(&mut app, key).await;
        let target = match app.confirm_modal.as_ref().map(|(_, action)| action) {
            Some(ConfirmAction::DiscardFanChangesSwitchProfile(target)) => *target,
            other => panic!("missing confirmation: {other:?}"),
        };
        assert_eq!(app.backend.get_platform_profile().await.unwrap(), Balanced);
        press(&mut app, KeyCode::Esc).await;
        assert_eq!(app.fan_curves, staged);
        assert_eq!(app.platform_profile, Balanced);
        press(&mut app, key).await;
        press(&mut app, KeyCode::Enter).await;
        assert_eq!(app.platform_profile, target);
        assert_eq!(app.backend.get_platform_profile().await.unwrap(), target);
        assert_eq!(app.fan_curves, app.applied_fan_curves);
    }
}
