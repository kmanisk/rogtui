use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{backend::TestBackend, Terminal};
use rogtui::{
    app::{ActiveTab, AppState},
    backend::{
        capabilities::{cycle_choice, HardwareCapabilities, LidValue, ANIME, ARMOURY, AURA, SLASH},
        mock::MockBackend,
        types::PlatformProfile,
        Backend,
    },
    handler::handle_key_event,
    ui::{aura::is_aura_field_supported, render_ui, system::available_system_rows},
};
use zbus::{
    fdo::ManagedObjects,
    zvariant::{OwnedValue, Value},
};

fn add(objects: &mut ManagedObjects, path: &str, interface: &str, props: Vec<(&str, OwnedValue)>) {
    objects.entry(path.try_into().unwrap()).or_default().insert(
        interface.try_into().unwrap(),
        props
            .into_iter()
            .map(|(name, v)| (name.to_string(), v))
            .collect(),
    );
}
fn numbers(values: &[u32]) -> OwnedValue {
    OwnedValue::try_from(Value::from(values.to_vec())).unwrap()
}

#[test]
fn discovers_only_reported_interfaces_properties_and_modes() {
    let mut objects = ManagedObjects::new();
    add(
        &mut objects,
        "/xyz/ljones/aura/rog_keyboard",
        AURA,
        vec![
            ("SupportedBasicModes", numbers(&[0, 1, 7, 7])),
            ("SupportedBrightness", numbers(&[0, 2, 3, 99])),
            ("SupportedPowerZones", numbers(&[0, 1, 2])),
        ],
    );
    add(
        &mut objects,
        "/xyz/ljones/asus_armoury/new_feature",
        ARMOURY,
        vec![],
    );
    add(
        &mut objects,
        "/xyz/ljones/aura/anime",
        ANIME,
        vec![
            ("EnableDisplay", OwnedValue::from(true)),
            ("Brightness", OwnedValue::from(2u32)),
            ("BuiltinsEnabled", OwnedValue::from(false)),
            // Wrong D-Bus type: must not become a control.
            ("OffWhenUnplugged", OwnedValue::from(1u32)),
            ("UnknownDangerousProperty", OwnedValue::from(true)),
        ],
    );
    add(
        &mut objects,
        "/xyz/ljones/aura/slash",
        SLASH,
        vec![
            ("Enabled", OwnedValue::from(true)),
            ("Brightness", OwnedValue::from(128u8)),
            ("Mode", OwnedValue::from(0x19u8)),
            ("Interval", OwnedValue::from(9u8)),
        ],
    );
    let c = HardwareCapabilities::discover(&objects);
    assert_eq!(
        c.aura_path.as_deref(),
        Some("/xyz/ljones/aura/rog_keyboard")
    );
    assert_eq!(c.aura_brightness, vec![0, 2, 3]);
    assert_eq!(c.aura_modes, vec![0, 1, 7]);
    assert_eq!(c.armoury_nodes, vec!["new_feature"]);
    assert!(c.aura_power);
    assert_eq!(c.lid_controls.len(), 6);
    assert!(c
        .lid_controls
        .iter()
        .any(|c| c.value == LidValue::SlashBrightness(128)));
    assert!(!c
        .lid_controls
        .iter()
        .any(|c| c.property == "UnknownDangerousProperty"
            || c.property == "Interval"
            || c.property == "OffWhenUnplugged"));
    assert!(!c.mode_indices().contains(&2));
    assert!(c.mode_indices().contains(&(19 + 7)));
}

#[test]
fn absence_and_ambiguous_keyboard_do_not_invent_controls() {
    let mut objects = ManagedObjects::new();
    let empty = HardwareCapabilities::discover(&objects);
    assert!(!empty.keyboard_available());
    assert!(empty.lid_controls.is_empty());
    for path in ["/xyz/ljones/aura/one", "/xyz/ljones/aura/two"] {
        add(
            &mut objects,
            path,
            AURA,
            vec![("SupportedBrightness", numbers(&[0, 3]))],
        );
    }
    assert!(!HardwareCapabilities::discover(&objects).keyboard_available());
    add(
        &mut objects,
        "/xyz/ljones/aura/tuf",
        AURA,
        vec![("SupportedBrightness", numbers(&[0, 3]))],
    );
    let tuf = HardwareCapabilities::discover(&objects);
    assert_eq!(tuf.aura_path.as_deref(), Some("/xyz/ljones/aura/tuf"));
}

#[test]
fn choices_and_lid_values_are_bounded() {
    assert_eq!(cycle_choice::<u32>(&[], 1, 1), None);
    assert_eq!(cycle_choice(&[0, 2, 3], 0, 1), Some(2));
    assert_eq!(cycle_choice(&[0, 2, 3], 0, -1), Some(3));
    assert_eq!(
        LidValue::SlashBrightness(250).adjusted(1),
        LidValue::SlashBrightness(255)
    );
    assert_eq!(
        LidValue::SlashBrightness(5).adjusted(-1),
        LidValue::SlashBrightness(0)
    );
    assert_eq!(
        LidValue::AnimeBrightness(3).adjusted(1),
        LidValue::AnimeBrightness(3)
    );
    assert_eq!(
        LidValue::SlashInterval(5).adjusted(1),
        LidValue::SlashInterval(5)
    );
    assert_eq!(
        LidValue::SlashMode(0x19).adjusted(1),
        LidValue::SlashMode(0x25)
    );
}

async fn press(app: &mut AppState<MockBackend>, key: char) {
    handle_key_event(app, KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)).await;
}
fn render(app: &AppState<MockBackend>, width: u16, height: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    term.draw(|f| render_ui(f, app)).unwrap();
    term.backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect()
}

#[tokio::test]
async fn tuf_and_rog_show_only_supported_lid_controls_and_edit_simulated_values() {
    let mut tuf = AppState::new(MockBackend::new()).await.unwrap();
    tuf.current_tab = ActiveTab::Aura;
    let text = render(&tuf, 104, 30);
    assert!(!text.contains("Lid Lighting"));
    assert!(!is_aura_field_supported(&tuf, 13));

    let mut rog = AppState::new(MockBackend::with_capabilities(
        HardwareCapabilities::mock_rog(),
    ))
    .await
    .unwrap();
    rog.current_tab = ActiveTab::Aura;
    for i in 0..rog.capabilities.lid_controls.len() {
        rog.aura_selected_field = 13 + i;
        let control = rog.capabilities.lid_controls[i].clone();
        let expected = control.value.adjusted(1);
        assert!(is_aura_field_supported(&rog, 13 + i));
        let text = render(&rog, 80, 24);
        assert!(
            text.contains(control.label),
            "selected row not visible: {}",
            control.label
        );
        press(&mut rog, 'l').await;
        assert_eq!(rog.capabilities.lid_controls[i].value, expected);
        let actual = rog.backend.hardware_capabilities().await.unwrap();
        assert_eq!(actual.lid_controls[i].value, expected);
    }
}

#[tokio::test]
async fn no_keyboard_or_panel_controls_is_safe_and_profile_choices_are_respected() {
    let mut app = AppState::new(MockBackend::with_capabilities(
        HardwareCapabilities::default(),
    ))
    .await
    .unwrap();
    app.current_tab = ActiveTab::Aura;
    for key in ['j', 'k', 'h', 'l', 'm', 'b', ' '] {
        press(&mut app, key).await;
    }
    assert!(!is_aura_field_supported(&app, 0));
    assert!(render(&app, 104, 30).contains("No supported, unambiguous keyboard"));
    app.sensors.panel_overdrive = None;
    app.sensors.screen_auto_brightness = None;
    app.current_tab = ActiveTab::System;
    assert_eq!(available_system_rows(&app), vec![2]);
    assert!(!render(&app, 104, 30).contains("Panel overdrive"));
    app.current_tab = ActiveTab::Dashboard;
    app.profile_choices = vec![PlatformProfile::Quiet, PlatformProfile::Balanced];
    app.platform_profile = PlatformProfile::Balanced;
    press(&mut app, 'l').await;
    assert_eq!(app.platform_profile, PlatformProfile::Quiet);
    press(&mut app, 'h').await;
    assert_eq!(app.platform_profile, PlatformProfile::Balanced);
}
