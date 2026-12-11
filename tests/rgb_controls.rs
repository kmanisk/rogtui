use crossterm::event::{KeyCode, KeyEvent};
use rogtui::{
    app::{ActiveTab, AppState},
    backend::{mock::MockBackend, types::SoftwareEffect, Backend},
    handler::handle_key_event,
    ui::{
        self,
        aura::{is_aura_field_supported, normalize_rgb_controls, rgb_shortcuts},
    },
};

async fn press(app: &mut AppState<MockBackend>, c: char) {
    handle_key_event(app, KeyEvent::from(KeyCode::Char(c))).await;
}

fn render(app: &AppState<MockBackend>, help: bool) -> String {
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(140, 40)).unwrap();
    term.draw(|f| {
        let area = f.area();
        if help {
            ui::widgets::render_help_overlay(f, area, app, &app.theme);
        } else {
            ui::render_ui(f, app);
        }
    })
    .unwrap();
    let buf = term.backend().buffer();
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn all_software_modes_expose_only_relevant_color_controls() {
    use SoftwareEffect::*;
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Aura;
    app.aura_brightness = 3;
    for effect in SoftwareEffect::all_custom() {
        app.active_software_effect = *effect;
        let configurable = matches!(effect, VoicePulse | AudioPulse | Strobe);
        assert_eq!(is_aura_field_supported(&app, 2), configurable, "{effect:?}");
        let keys = rgb_shortcuts(&app);
        for key in ["p/P", "c", "#"] {
            assert_eq!(
                keys.iter().any(|(k, _)| *k == key),
                configurable,
                "{effect:?} {key}"
            );
        }
        assert_eq!(
            !ui::aura::get_presets_for_app(&app).is_empty(),
            configurable
        );
        if !configurable {
            let color = app.aura_data.color1;
            for key in ['p', 'P', 'c', '#'] {
                press(&mut app, key).await;
            }
            assert_eq!(app.aura_data.color1, color);
            assert!(!app.show_color_picker_modal);
            assert!(app.hex_input_buffer.is_none());
        }
        let screen = render(&app, false);
        let help = render(&app, true);
        assert_eq!(screen.contains("p/P preset"), configurable, "{effect:?}");
        assert_eq!(screen.contains("c picker"), configurable, "{effect:?}");
        assert_eq!(screen.contains("# hex"), configurable, "{effect:?}");
        assert_eq!(help.contains("p/P"), configurable, "{effect:?}");
        assert!(!help.contains("Quick cycle Platform Profile"));
    }
}

#[tokio::test]
async fn native_modes_and_off_state_have_contextual_controls() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Aura;
    app.aura_brightness = 3;
    for mode in [0, 1, 2, 10] {
        app.aura_mode = mode;
        let has_color = mode != 2;
        assert_eq!(
            rgb_shortcuts(&app).iter().any(|(k, _)| *k == "p/P"),
            has_color
        );
        assert_eq!(render(&app, false).contains("c picker"), has_color);
    }
    app.aura_brightness = 0;
    app.show_color_picker_modal = true;
    app.hex_input_buffer = Some("aa".into());
    app.aura_selected_field = 3;
    normalize_rgb_controls(&mut app);
    assert_eq!(app.aura_selected_field, 0);
    assert!(!app.show_color_picker_modal && app.hex_input_buffer.is_none());
    let keys = rgb_shortcuts(&app);
    assert!(keys.contains(&("b", "brightness on")));
    assert!(!keys
        .iter()
        .any(|(k, _)| matches!(*k, "p/P" | "c" | "#" | "m/M")));
}

#[tokio::test]
async fn external_effect_change_closes_obsolete_editor_and_moves_selection() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Aura;
    app.active_software_effect = SoftwareEffect::VoicePulse;
    app.aura_selected_field = 2;
    app.open_color_picker(1);
    assert!(app.show_color_picker_modal);
    app.backend.set_aura_mode(2).await.unwrap();
    rogtui::daemon::reconcile_rgb(&mut app, None).await.unwrap();
    assert!(!app.show_color_picker_modal);
    assert_eq!(app.aura_selected_field, 1);
    assert_eq!(app.active_software_effect, SoftwareEffect::None);
}

#[tokio::test]
async fn no_keyboard_has_no_keyboard_shortcuts() {
    let mut app = AppState::new(MockBackend::new()).await.unwrap();
    app.current_tab = ActiveTab::Aura;
    app.capabilities.aura_path = None;
    let keys = rgb_shortcuts(&app);
    assert!(!keys
        .iter()
        .any(|(k, _)| matches!(*k, "p/P" | "c" | "#" | "m/M" | "b/B" | "b")));
    assert!(!render(&app, false).contains("c picker"));
}
