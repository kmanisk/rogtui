//! Capability discovery based on asusd's ObjectManager, not laptop marketing names.
use zbus::{fdo::ManagedObjects, zvariant::OwnedValue};

pub const AURA: &str = "xyz.ljones.Aura";
pub const ANIME: &str = "xyz.ljones.Anime";
pub const SLASH: &str = "xyz.ljones.Slash";
pub const ARMOURY: &str = "xyz.ljones.AsusArmoury";

type PropertyLabels = &'static [(&'static str, &'static str)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LidValue {
    Toggle(bool),
    AnimeBrightness(u32),
    SlashBrightness(u8),
    SlashInterval(u8),
    SlashMode(u8),
}

// asusctl 6.x Slash protocol values (not sequential indices).
pub const SLASH_MODES: &[(u8, &str)] = &[
    (0x06, "Static"),
    (0x10, "Bounce"),
    (0x12, "Slash"),
    (0x13, "Loading"),
    (0x1d, "BitStream"),
    (0x1a, "Transmission"),
    (0x19, "Flow"),
    (0x25, "Flux"),
    (0x24, "Phantom"),
    (0x26, "Spectrum"),
    (0x32, "Hazard"),
    (0x33, "Interfacing"),
    (0x34, "Ramp"),
    (0x42, "GameOver"),
    (0x43, "Start"),
    (0x44, "Buzzer"),
];

impl LidValue {
    pub fn adjusted(&self, dir: i32) -> Self {
        match *self {
            Self::Toggle(v) => Self::Toggle(!v),
            Self::AnimeBrightness(v) => Self::AnimeBrightness((v as i32 + dir).clamp(0, 3) as u32),
            Self::SlashBrightness(v) => {
                Self::SlashBrightness((i32::from(v) + dir * 16).clamp(0, 255) as u8)
            }
            Self::SlashInterval(v) => Self::SlashInterval((i32::from(v) + dir).clamp(0, 5) as u8),
            Self::SlashMode(v) => {
                let choices: Vec<_> = SLASH_MODES.iter().map(|&(id, _)| id).collect();
                Self::SlashMode(cycle_choice(&choices, v, dir).unwrap_or(v))
            }
        }
    }
    pub fn display(&self) -> String {
        match *self {
            Self::Toggle(v) => if v { "On" } else { "Off" }.into(),
            Self::AnimeBrightness(v) => ["Off", "Low", "Med", "High"]
                .get(v as usize)
                .unwrap_or(&"Unknown")
                .to_string(),
            Self::SlashBrightness(v) => format!("{v}/255"),
            Self::SlashInterval(v) => format!("{v}/5"),
            Self::SlashMode(v) => SLASH_MODES
                .iter()
                .find(|&&(id, _)| id == v)
                .map(|&(_, name)| name.to_string())
                .unwrap_or_else(|| format!("Unknown ({v})")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LidControl {
    pub path: String,
    pub interface: &'static str,
    pub property: &'static str,
    pub label: &'static str,
    pub value: LidValue,
}

#[derive(Debug, Clone, Default)]
pub struct HardwareCapabilities {
    pub aura_path: Option<String>,
    pub aura_modes: Vec<u32>,
    pub aura_brightness: Vec<u32>,
    pub aura_power: bool,
    pub armoury_nodes: Vec<String>,
    pub lid_controls: Vec<LidControl>,
    pub interfaces: Vec<String>,
}

fn u32_list(value: Option<&OwnedValue>) -> Vec<u32> {
    value
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| Vec::<u32>::try_from(v).ok())
        .unwrap_or_default()
}

impl HardwareCapabilities {
    pub fn mock() -> Self {
        Self {
            aura_path: Some("/mock/aura".into()),
            aura_modes: vec![0, 1, 2, 10],
            aura_brightness: vec![0, 1, 2, 3],
            aura_power: true,
            ..Self::default()
        }
    }

    /// Synthetic ROG-style fixture, deliberately not a claim about any model.
    pub fn mock_rog() -> Self {
        let mut caps = Self::mock();
        caps.aura_path = Some("/mock/rog/aura".into());
        caps.aura_modes.extend([3, 4, 5, 6, 7, 8, 11, 12]);
        caps.interfaces = vec![AURA.into(), ANIME.into(), SLASH.into()];
        for (interface, property, label, value) in [
            (
                ANIME,
                "EnableDisplay",
                "AniMe display",
                LidValue::Toggle(true),
            ),
            (
                ANIME,
                "Brightness",
                "AniMe brightness",
                LidValue::AnimeBrightness(2),
            ),
            (
                ANIME,
                "BuiltinsEnabled",
                "AniMe animations",
                LidValue::Toggle(true),
            ),
            (
                ANIME,
                "OffWhenUnplugged",
                "AniMe battery-off",
                LidValue::Toggle(true),
            ),
            (SLASH, "Enabled", "Slash display", LidValue::Toggle(true)),
            (
                SLASH,
                "Brightness",
                "Slash brightness",
                LidValue::SlashBrightness(128),
            ),
            (SLASH, "Mode", "Slash mode", LidValue::SlashMode(0x19)),
            (
                SLASH,
                "Interval",
                "Slash interval",
                LidValue::SlashInterval(2),
            ),
        ] {
            caps.lid_controls.push(LidControl {
                path: format!(
                    "/mock/{}",
                    if interface == ANIME { "anime" } else { "slash" }
                ),
                interface,
                property,
                label,
                value,
            });
        }
        caps
    }

    pub fn report(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = writeln!(out, "ASUS capability inventory");
        let _ = writeln!(
            out,
            "Interfaces: {}",
            if self.interfaces.is_empty() {
                "none reported".into()
            } else {
                self.interfaces.join(", ")
            }
        );
        let _ = writeln!(
            out,
            "Aura device: {}",
            self.aura_path.as_deref().unwrap_or("none / ambiguous")
        );
        let _ = writeln!(out, "Firmware modes: {:?}", self.aura_modes);
        let _ = writeln!(out, "Brightness levels: {:?}", self.aura_brightness);
        let _ = writeln!(out, "Keyboard power zone: {}", self.aura_power);
        let _ = writeln!(out, "Armoury nodes: {}", self.armoury_nodes.join(", "));
        let _ = writeln!(out, "Lid lighting controls: {}", self.lid_controls.len());
        for control in &self.lid_controls {
            let _ = writeln!(
                out,
                "  {}: {} ({} {}.{})",
                control.label,
                control.value.display(),
                control.path,
                control.interface,
                control.property
            );
        }
        out
    }

    pub fn discover(objects: &ManagedObjects) -> Self {
        let mut caps = Self::default();
        let mut aura_paths = Vec::new();
        for (path, interfaces) in objects {
            for (interface, props) in interfaces {
                let iface = interface.as_str();
                if iface.starts_with("xyz.ljones.") {
                    caps.interfaces.push(iface.to_string());
                }
                if iface == AURA {
                    aura_paths.push((path.as_str(), props));
                } else if iface == ARMOURY {
                    if let Some(node) = path.as_str().strip_prefix("/xyz/ljones/asus_armoury/") {
                        if !node.is_empty() && !node.contains('/') {
                            caps.armoury_nodes.push(node.to_string());
                        }
                    }
                } else if iface == ANIME || iface == SLASH {
                    // Only known, typed, documented properties. Unknown properties are
                    // never interpreted as writable hardware controls.
                    let (interface, toggles, numbers): (_, PropertyLabels, PropertyLabels) =
                        if iface == ANIME {
                            (
                                ANIME,
                                &[
                                    ("EnableDisplay", "AniMe display"),
                                    ("BuiltinsEnabled", "AniMe animations"),
                                    ("OffWhenLidClosed", "AniMe lid-off"),
                                    ("OffWhenSuspended", "AniMe suspend-off"),
                                    ("OffWhenUnplugged", "AniMe battery-off"),
                                ],
                                &[("Brightness", "AniMe brightness")],
                            )
                        } else {
                            (
                                SLASH,
                                &[
                                    ("Enabled", "Slash display"),
                                    ("ShowOnBattery", "Slash on battery"),
                                    ("ShowOnBoot", "Slash on boot"),
                                    ("ShowOnShutdown", "Slash on shutdown"),
                                    ("ShowOnSleep", "Slash on sleep"),
                                    ("ShowBatteryWarning", "Slash battery warn"),
                                ],
                                &[
                                    ("Brightness", "Slash brightness"),
                                    ("Interval", "Slash interval"),
                                    ("Mode", "Slash mode"),
                                ],
                            )
                        };
                    for &(property, label) in toggles {
                        if let Some(value) =
                            props.get(property).and_then(|v| bool::try_from(v).ok())
                        {
                            caps.lid_controls.push(LidControl {
                                path: path.to_string(),
                                interface,
                                property,
                                label,
                                value: LidValue::Toggle(value),
                            });
                        }
                    }
                    for &(property, label) in numbers {
                        let value = props
                            .get(property)
                            .and_then(|v| match (interface, property) {
                                (ANIME, "Brightness") => u32::try_from(v)
                                    .ok()
                                    .filter(|&n| n <= 3)
                                    .map(LidValue::AnimeBrightness),
                                (SLASH, "Brightness") => {
                                    u8::try_from(v).ok().map(LidValue::SlashBrightness)
                                }
                                (SLASH, "Mode") => u8::try_from(v).ok().map(LidValue::SlashMode),
                                (SLASH, "Interval") => u8::try_from(v)
                                    .ok()
                                    .filter(|&n| n <= 5)
                                    .map(LidValue::SlashInterval),
                                _ => None,
                            });
                        if let Some(value) = value {
                            caps.lid_controls.push(LidControl {
                                path: path.to_string(),
                                interface,
                                property,
                                label,
                                value,
                            });
                        }
                    }
                }
            }
        }
        // TUF's canonical keyboard path is unambiguous. For other devices,
        // accept a sole Aura interface; do not guess among multiple devices.
        let chosen = aura_paths
            .iter()
            .find(|(p, _)| *p == "/xyz/ljones/aura/tuf")
            .or_else(|| {
                if aura_paths.len() == 1 {
                    aura_paths.first()
                } else {
                    None
                }
            });
        if let Some((path, props)) = chosen {
            caps.aura_path = Some((*path).into());
            caps.aura_modes = u32_list(props.get("SupportedBasicModes"));
            caps.aura_brightness = u32_list(props.get("SupportedBrightness"));
            caps.aura_brightness.retain(|&v| v <= 3);
            caps.aura_modes.sort_unstable();
            caps.aura_modes.dedup();
            caps.aura_brightness.sort_unstable();
            caps.aura_brightness.dedup();
            caps.aura_power = u32_list(props.get("SupportedPowerZones")).contains(&1);
        }
        caps.armoury_nodes.sort();
        caps.interfaces.sort();
        caps.interfaces.dedup();
        caps.lid_controls.sort_by(|a, b| {
            (a.path.as_str(), a.interface, a.label).cmp(&(b.path.as_str(), b.interface, b.label))
        });
        caps
    }

    pub fn keyboard_available(&self) -> bool {
        self.aura_path.is_some() && !self.aura_brightness.is_empty()
    }

    pub fn mode_indices(&self) -> Vec<usize> {
        let mut modes: Vec<_> = [0, 1, 2, 10]
            .iter()
            .enumerate()
            .filter_map(|(i, m)| self.aura_modes.contains(m).then_some(i))
            .collect();
        if self.aura_modes.contains(&0) {
            modes.extend(4..19);
        }
        modes.extend(
            self.aura_modes
                .iter()
                .filter(|&&m| !matches!(m, 0 | 1 | 2 | 10))
                .map(|&m| 19 + m as usize),
        );
        modes
    }

    pub fn firmware_mode_supported(&self, mode: u32) -> bool {
        self.aura_modes.contains(&mode)
    }
}

pub fn cycle_choice<T: Copy + PartialEq>(choices: &[T], current: T, dir: i32) -> Option<T> {
    if choices.is_empty() {
        return None;
    }
    let index = choices.iter().position(|&v| v == current);
    let next = match index {
        Some(i) => (i as i32 + dir).rem_euclid(choices.len() as i32) as usize,
        None if dir < 0 => choices.len() - 1,
        None => 0,
    };
    Some(choices[next])
}
