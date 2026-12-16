//! Persistent application model: profiles, options, saving and loading.
//!
//! RimTune is free software: you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the Free
//! Software Foundation, either version 3 of the License, or (at your option) any
//! later version.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const APP_NAME: &str = "RimTune";
pub const REPO_URL: &str = "https://github.com/Imustyk/rimtune";
pub const LICENSE_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";
pub const ACCENTS: [&str; 5] = ["blue", "crimson", "emerald", "violet", "amber"];
pub const PROFILE_ICONS: [&str; 6] = ["wheel", "flag", "truck", "gamepad", "gauge", "zap"];
pub const PROFILE_COLORS: [&str; 6] = [
    "#1aa8ff", "#ffb224", "#35e0a1", "#ff5470", "#9a7bff", "#6ee7ff",
];

pub const MIN_ANGLE: u16 = 270;
pub const MAX_ANGLE: u16 = 1080;
pub const ANGLE_STEP: u16 = 30;
pub const DEFAULT_ANGLE: u16 = 900;
pub const DEFAULT_FFB: u8 = 78;
pub const DEFAULT_DAMPER: u8 = 16;
pub const DEFAULT_SPRING: u8 = 10;
pub const DEFAULT_CENTERING: u8 = 100;
pub const DEFAULT_DEADZONE: u8 = 2;
pub const DEFAULT_SENSITIVITY: u8 = 50;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    pub locked: bool,
    /// Steering range in degrees, clamped to 270..=1080 and rounded to 30.
    pub angle: u16,
    /// Overall force feedback strength, 0..=100.
    pub ffb: u8,
    /// Damper / resistance force, 0..=100.
    pub damper: u8,
    /// Spring / centering force, 0..=100.
    pub spring: u8,
    /// Auto-centering strength, 0..=100.
    pub centering: u8,
    /// Auto-center enabled flag.
    pub auto_center: bool,
    /// Monitor deadzone percentage, 0..=20. Telemetry display only.
    pub deadzone: u8,
    /// Monitor steering sensitivity, 0..=100. Telemetry display only.
    pub sensitivity: u8,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: "default".into(),
            name: "Default".into(),
            description: "Balanced setup for everyday driving.".into(),
            icon: "wheel".into(),
            color: "#1aa8ff".into(),
            locked: true,
            angle: DEFAULT_ANGLE,
            ffb: DEFAULT_FFB,
            damper: DEFAULT_DAMPER,
            spring: DEFAULT_SPRING,
            centering: DEFAULT_CENTERING,
            auto_center: true,
            deadzone: DEFAULT_DEADZONE,
            sensitivity: DEFAULT_SENSITIVITY,
        }
    }
}

impl Profile {
    pub fn balanced(id: &str, name: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            locked: false,
            ..Self::default()
        }
    }

    /// Clamp every value into a range the wheel and the UI understand.
    pub fn normalized(mut self) -> Self {
        self.id = self.id.trim().to_string();
        if self.id.is_empty() {
            self.id = unique_id("profile");
        }
        self.name = clean_text(&self.name, 32);
        if self.name.is_empty() {
            self.name = "Unnamed profile".into();
        }
        self.description = clean_text(&self.description, 80);
        if !PROFILE_ICONS.contains(&self.icon.as_str()) {
            self.icon = "flag".into();
        }
        if !is_hex_color(&self.color) {
            self.color = PROFILE_COLORS[0].into();
        }
        self.angle = normalize_angle(self.angle);
        self.ffb = self.ffb.min(100);
        self.damper = self.damper.min(100);
        self.spring = self.spring.min(100);
        self.centering = self.centering.min(100);
        self.deadzone = self.deadzone.min(20);
        self.sensitivity = self.sensitivity.min(100);
        self
    }

    pub fn icon_index(&self) -> usize {
        PROFILE_ICONS
            .iter()
            .position(|i| *i == self.icon)
            .unwrap_or(1)
    }

    pub fn color_index(&self) -> usize {
        // Compare case-insensitively so imported backups stay predictable.
        PROFILE_COLORS
            .iter()
            .position(|c| c.eq_ignore_ascii_case(&self.color))
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub accent: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: "blue".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Simulated input and simulated force tests instead of real hardware.
    pub demo_input: bool,
    pub reduce_motion: bool,
    pub auto_connect: bool,
    pub notifications: bool,
    /// Keep app-generated spring and damper effects active on the wheel.
    pub hold_feel: bool,
    /// Closing the window keeps the app running in the system tray.
    pub close_to_tray: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            demo_input: false,
            reduce_motion: false,
            auto_connect: true,
            notifications: true,
            hold_feel: false,
            close_to_tray: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AppState {
    pub profiles: Vec<Profile>,
    pub active_profile_id: String,
    pub appearance: Appearance,
    pub options: Options,
}

impl Default for AppState {
    fn default() -> Self {
        let profiles = default_profiles();
        Self {
            active_profile_id: profiles[0].id.clone(),
            profiles,
            appearance: Appearance::default(),
            options: Options::default(),
        }
    }
}

impl AppState {
    pub fn normalized(mut self) -> Self {
        self.profiles = self
            .profiles
            .into_iter()
            .map(Profile::normalized)
            .collect();
        if self.profiles.is_empty() {
            self.profiles = default_profiles();
        }
        // Profile ids must be unique; duplicates get a numeric suffix.
        let mut seen: Vec<String> = Vec::new();
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            if seen.iter().any(|id| id == &profile.id) {
                let base = format!("{}-{}", profile.id, index);
                let mut candidate = base.clone();
                let mut n = 1;
                while seen.iter().any(|id| id == &candidate) {
                    candidate = format!("{base}-{n}");
                    n += 1;
                }
                profile.id = candidate;
            }
            seen.push(profile.id.clone());
        }
        // Exactly one profile should be the locked "Default".
        if !self.profiles.iter().any(|p| p.id == "default") {
            let mut default = Profile::default();
            default.color = "#1aa8ff".into();
            self.profiles.insert(0, default);
        }
        for profile in &mut self.profiles {
            profile.locked = profile.id == "default";
        }
        if !self.profiles.iter().any(|p| p.id == self.active_profile_id) {
            self.active_profile_id = self.profiles[0].id.clone();
        }
        if !ACCENTS.contains(&self.appearance.accent.as_str()) {
            self.appearance.accent = "blue".into();
        }
        self
    }

    pub fn active_index(&self) -> usize {
        self.profiles
            .iter()
            .position(|p| p.id == self.active_profile_id)
            .unwrap_or(0)
    }

    pub fn active_profile(&self) -> &Profile {
        &self.profiles[self.active_index()]
    }

    pub fn active_profile_mut(&mut self) -> &mut Profile {
        let index = self.active_index();
        &mut self.profiles[index]
    }

    pub fn new_profile_id(&self, base: &str) -> String {
        let slug: String = base
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        let stem = if slug.is_empty() {
            "profile".to_string()
        } else {
            slug
        };
        let mut candidate = format!("{stem}-{}", unix_secs());
        let mut n = 2;
        while self.profiles.iter().any(|p| p.id == candidate) {
            candidate = format!("{stem}-{}-{n}", unix_secs());
            n += 1;
        }
        candidate
    }
}

pub fn default_profiles() -> Vec<Profile> {
    vec![
        Profile::default(),
        Profile {
            id: "assetto".into(),
            name: "Assetto Corsa".into(),
            description: "Precision GT and formula racing.".into(),
            icon: "flag".into(),
            color: "#ffb224".into(),
            locked: false,
            angle: 900,
            ffb: 86,
            damper: 14,
            spring: 8,
            centering: 100,
            auto_center: true,
            deadzone: 1,
            sensitivity: 55,
        },
        Profile {
            id: "ets2".into(),
            name: "Euro Truck Simulator 2".into(),
            description: "Smooth long-haul steering with extra resistance.".into(),
            icon: "truck".into(),
            color: "#35e0a1".into(),
            locked: false,
            angle: 1080,
            ffb: 64,
            damper: 34,
            spring: 20,
            centering: 100,
            auto_center: true,
            deadzone: 4,
            sensitivity: 36,
        },
        Profile {
            id: "dirt".into(),
            name: "DiRT Rally 2.0".into(),
            description: "Fast countersteer and raw loose-surface feedback.".into(),
            icon: "gamepad".into(),
            color: "#ff5470".into(),
            locked: false,
            angle: 540,
            ffb: 92,
            damper: 10,
            spring: 6,
            centering: 100,
            auto_center: true,
            deadzone: 0,
            sensitivity: 70,
        },
        Profile {
            id: "f1".into(),
            name: "F1 24".into(),
            description: "Low-angle formula setup with crisp force feedback.".into(),
            icon: "zap".into(),
            color: "#9a7bff".into(),
            locked: false,
            angle: 360,
            ffb: 88,
            damper: 8,
            spring: 4,
            centering: 100,
            auto_center: true,
            deadzone: 0,
            sensitivity: 80,
        },
        Profile {
            id: "ccd".into(),
            name: "City Car Driving".into(),
            description: "Comfortable 900 degree setup for daily commutes.".into(),
            icon: "gauge".into(),
            color: "#6ee7ff".into(),
            locked: false,
            angle: 900,
            ffb: 56,
            damper: 24,
            spring: 16,
            centering: 100,
            auto_center: true,
            deadzone: 3,
            sensitivity: 45,
        },
    ]
}

pub fn config_path() -> PathBuf {
    config_file("RimTune")
}

/// `folder` is "ThrustmasterHub" for settings saved before the app was renamed.
fn config_file(folder: &str) -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(folder).join("state.json")
}

impl AppState {
    pub fn load() -> Self {
        let raw = fs::read_to_string(config_path())
            .or_else(|_| fs::read_to_string(config_file("ThrustmasterHub")));
        let Ok(raw) = raw else {
            return Self::default();
        };
        match serde_json::from_str::<AppState>(&raw) {
            Ok(state) => state.normalized(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not create config folder: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| format!("Could not write config: {e}"))
    }

    pub fn export_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_backup(raw: &str) -> Result<Self, String> {
        serde_json::from_str::<AppState>(raw)
            .map(AppState::normalized)
            .map_err(|e| format!("Invalid backup file: {e}"))
    }
}

pub fn normalize_angle(angle: u16) -> u16 {
    let clamped = angle.clamp(MIN_ANGLE, MAX_ANGLE);
    let step = ANGLE_STEP as f32;
    let rounded = ((clamped as f32 / step).round() * step) as u16;
    rounded.clamp(MIN_ANGLE, MAX_ANGLE)
}

/// Shape the steering value shown in the app's input monitor.
///
/// `x` is in -1..=1, `deadzone` is 0..=20 percent and `sensitivity` is 0..=100
/// (50 is linear). This does **not** modify the data games receive from the
/// wheel; it only affects visualisations inside RimTune.
pub fn shape_input(x: f32, deadzone: u8, sensitivity: u8) -> f32 {
    let x = x.clamp(-1.0, 1.0);
    let dz = (deadzone.min(20) as f32 / 100.0).min(0.95);
    let mag = x.abs();
    if mag <= dz {
        return 0.0;
    }
    let rescaled = ((mag - dz) / (1.0 - dz)).clamp(0.0, 1.0);
    let exponent = 2.0_f32.powf((50.0 - sensitivity.min(100) as f32) / 50.0 * 0.85);
    x.signum() * rescaled.powf(exponent)
}

pub fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn clean_text(value: &str, max_chars: usize) -> String {
    value.trim().chars().take(max_chars).collect()
}

fn unique_id(prefix: &str) -> String {
    format!("{prefix}-{}", unix_secs())
}

pub fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_is_valid() {
        let state = AppState::default().normalized();
        assert_eq!(state.profiles.len(), 6);
        assert_eq!(state.active_profile_id, "default");
        assert!(state.profiles[0].locked);
        assert_eq!(state.profiles[0].angle, 900);
        assert_eq!(state.profiles[1].color, "#ffb224");
        assert!(!state.options.demo_input);
        assert!(state.options.auto_connect);
    }

    #[test]
    fn normalization_clamps_and_repairs() {
        let raw = r##"{
            "profiles": [
                {"id":"default","name":"  Default  ","angle":1001,"ffb":255,"damper":250,"spring":101,"deadzone":99,"sensitivity":250,"color":"nope","icon":"rocket","centering":101},
                {"id":"default","name":"Twin","angle":10,"ffb":50,"color":"#ABCDEF","icon":"flag"}
            ],
            "activeProfileId": "missing",
            "appearance": {"accent": "pink"},
            "options": {"demoInput": true}
        }"##;
        let state = AppState::from_backup(raw).unwrap();
        assert_eq!(state.profiles[0].name, "Default");
        assert_eq!(state.profiles[0].angle, 990);
        assert_eq!(state.profiles[0].ffb, 100);
        assert_eq!(state.profiles[0].damper, 100);
        assert_eq!(state.profiles[0].sensitivity, 100);
        assert_eq!(state.profiles[0].spring, 100);
        assert_eq!(state.profiles[0].deadzone, 20);
        assert_eq!(state.profiles[0].icon, "flag");
        assert_eq!(state.profiles[0].color, PROFILE_COLORS[0]);
        assert_ne!(state.profiles[1].id, "default");
        assert!(!state.profiles[1].locked);
        assert_eq!(state.profiles[1].angle, MIN_ANGLE);
        assert_eq!(state.active_profile_id, "default");
        assert_eq!(state.appearance.accent, "blue");
        assert!(state.options.demo_input);
        assert!(state.options.auto_connect);
    }

    #[test]
    fn empty_profiles_fall_back_to_defaults() {
        let state = AppState::from_backup(r#"{"profiles":[]}"#).unwrap();
        assert_eq!(state.profiles.len(), 6);
        assert_eq!(state.active_profile_id, "default");
    }

    #[test]
    fn shaping_respects_deadzone_and_center() {
        assert_eq!(shape_input(0.0, 5, 50), 0.0);
        assert_eq!(shape_input(0.04, 5, 50), 0.0);
        assert!((shape_input(0.5, 0, 50) - 0.5).abs() < 1e-5);
        assert!(shape_input(0.5, 0, 100) > 0.5);
        assert!(shape_input(0.5, 0, 0) < 0.5);
        assert!(shape_input(-0.5, 0, 50) < 0.0);
        assert_eq!(shape_input(1.5, 0, 50), 1.0);
    }

    #[test]
    fn angle_is_rounded_to_thirty_degrees() {
        assert_eq!(normalize_angle(100), 270);
        assert_eq!(normalize_angle(899), 900);
        assert_eq!(normalize_angle(914), 900);
        assert_eq!(normalize_angle(916), 930);
        assert_eq!(normalize_angle(2000), 1080);
    }
}
