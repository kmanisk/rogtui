use rogtui::app::ActiveTab;
use rogtui::backend::types::SoftwareEffect;

#[test]
fn rgb_tab_polls_only_for_telemetry_effects_or_logging() {
    use SoftwareEffect::*;
    let cases = [
        (None, false),
        (RainbowWave, false),
        (ColorCycle, false),
        (FireFlicker, false),
        (Clouds, false),
        (ThemeSync, false),
        (Strobe, false),
        (VoicePulse, false),
        (AudioPulse, false),
        (AudioWave, false),
        (AmbientLight, false),
        (AmbientAudioSync, false),
        (Heatmap, true),
        (GpuMode, true),
        (BatteryStatus, true),
        (CpuLoad, true),
    ];

    for (effect, expected) in cases {
        assert_eq!(effect.needs_sensor_refresh(), expected, "{effect:?}");
        assert_eq!(
            ActiveTab::Aura.needs_sensor_refresh(effect, false),
            expected,
            "{effect:?}"
        );
        for &tab in ActiveTab::all() {
            assert!(tab.needs_sensor_refresh(effect, true), "{tab:?} {effect:?}");
        }
    }
}

#[test]
fn other_tabs_keep_their_previous_sensor_polling_policy() {
    let effects =
        std::iter::once(SoftwareEffect::None).chain(SoftwareEffect::all_custom().iter().copied());
    for effect in effects {
        for &tab in ActiveTab::all() {
            if tab == ActiveTab::Aura {
                continue;
            }
            let previously_polled = matches!(tab, ActiveTab::Dashboard | ActiveTab::FanCurves)
                || effect != SoftwareEffect::None;
            assert_eq!(
                tab.needs_sensor_refresh(effect, false),
                previously_polled,
                "{tab:?} {effect:?}"
            );
        }
    }
}

#[test]
fn only_active_animated_effects_use_fast_ui_polling() {
    use std::time::Duration;
    use SoftwareEffect::*;
    for effect in std::iter::once(None).chain(SoftwareEffect::all_custom().iter().copied()) {
        assert_eq!(effect.ui_poll_interval(0), Duration::from_millis(250));
        let expected = match effect {
            None | Heatmap | GpuMode | BatteryStatus | CpuLoad => 250,
            VoicePulse | AudioPulse | AudioWave | AmbientAudioSync => 33,
            AmbientLight => 50,
            _ => 70,
        };
        assert_eq!(effect.ui_poll_interval(3), Duration::from_millis(expected));
    }
}

#[test]
fn only_gpu_consumers_request_expensive_metrics() {
    use ActiveTab::*;
    use SoftwareEffect::*;
    for tab in [Dashboard, Power, FanCurves, Aura, System] {
        for effect in std::iter::once(None).chain(SoftwareEffect::all_custom().iter().copied()) {
            assert!(tab.needs_gpu_metrics(effect, true));
            assert_eq!(
                tab.needs_gpu_metrics(effect, false),
                matches!(tab, Dashboard | FanCurves) || effect == Heatmap
            );
        }
    }
}
