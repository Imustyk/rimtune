//! Application shell: persisted state, hardware synchronisation, simulation
//! and eframe wiring for RimTune.
//!
//! RimTune is free software: you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the Free
//! Software Foundation, either version 3 of the License, or (at your option)
//! any later version.

use crate::hardware::{Connection, HardwareHandle, HardwareSnapshot, TestKind};
use crate::icons::Icon;
use crate::model::{
    self, AppState, Profile, DEFAULT_DAMPER, DEFAULT_FFB, DEFAULT_SPRING, PROFILE_COLORS,
};
use crate::theme::{self, Palette};
use crate::tray::{self, Tray};
use eframe::egui;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Overview,
    Wheel,
    Test,
    Pedals,
    Profiles,
    Wheels,
    Settings,
}

impl View {
    pub fn title(self) -> &'static str {
        match self {
            View::Overview => "Overview",
            View::Wheel => "Wheel & FFB",
            View::Test => "Test",
            View::Pedals => "Pedals",
            View::Profiles => "Profiles",
            View::Wheels => "Supported wheels",
            View::Settings => "Settings",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            View::Overview => Icon::Grid,
            View::Wheel => Icon::Wheel,
            View::Test => Icon::Bolt,
            View::Pedals => Icon::Pedals,
            View::Profiles => Icon::Layers,
            View::Wheels => Icon::Shield,
            View::Settings => Icon::Sliders,
        }
    }
}

/// Input values prepared for the interface (after optional in-app shaping).
#[derive(Clone, Debug)]
pub struct DisplayInput {
    /// Shaped steering in -1..=1 (used by the in-app monitor only).
    pub wheel: f32,
    /// Unshaped steering in -1..=1.
    pub wheel_raw: f32,
    pub gas: f32,
    pub brake: f32,
    pub clutch: f32,
    /// Raw pedal values ordered as (gas, brake, clutch), each 0..=1023.
    pub raw_pedals: Option<(u16, u16, u16)>,
    pub pedals_present: bool,
    pub buttons: u32,
    pub hat: i8,
    pub simulated: bool,
    pub live: bool,
}

impl Default for DisplayInput {
    fn default() -> Self {
        Self {
            wheel: 0.0,
            wheel_raw: 0.0,
            gas: 0.0,
            brake: 0.0,
            clutch: 0.0,
            raw_pedals: None,
            pedals_present: false,
            buttons: 0,
            hat: -1,
            simulated: false,
            live: false,
        }
    }
}

impl DisplayInput {
    pub fn has_signal(&self) -> bool {
        self.live || self.simulated
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WheelTarget {
    pub angle: u16,
    pub gain: u8,
    pub autocenter: bool,
    pub centering: u8,
    pub feel: bool,
    pub spring: u8,
    pub damper: u8,
}

impl WheelTarget {
    fn from_state(state: &AppState) -> Self {
        let p = state.active_profile();
        Self {
            angle: p.angle,
            gain: p.ffb,
            autocenter: p.auto_center,
            centering: p.centering,
            feel: state.options.hold_feel,
            spring: p.spring,
            damper: p.damper,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub error: bool,
    pub created: Instant,
}

#[derive(Clone, Debug)]
pub struct ProfileEditor {
    pub profile: Profile,
    pub is_new: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    DeleteProfile { id: String },
    ResetAll,
}

#[derive(Clone, Debug)]
pub struct ConfirmDialog {
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub danger: bool,
    pub action: ConfirmAction,
}

#[derive(Clone, Debug)]
pub struct SimTest {
    pub kind: TestKind,
    pub started: Instant,
    pub duration: Duration,
    pub strength: u8,
}

/// Every control seen working since the last reset, for the input test.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeenInput {
    pub buttons: u32,
    pub hat: u8,
    pub left: f32,
    pub right: f32,
    /// Highest travel per pedal: gas, brake, clutch.
    pub pedals: [f32; 3],
}

pub struct HubApp {
    pub state: AppState,
    pub hardware: HardwareHandle,
    pub snapshot: HardwareSnapshot,
    pub view: View,
    pub toasts: Vec<Toast>,
    pub profile_editor: Option<ProfileEditor>,
    pub confirm: Option<ConfirmDialog>,
    /// Tests still to run after "Run all tests".
    pub test_queue: VecDeque<TestKind>,
    /// Most recent test, so the page can ask whether it was felt.
    pub last_test: Option<TestKind>,
    /// The user's answers, in `TestKind::ALL` order.
    pub test_results: [Option<bool>; 12],
    pub seen: SeenInput,
    pub test_strength: u8,
    pub test_duration_ms: u16,
    pub active_test: Option<(TestKind, Instant)>,
    pub sim_test: Option<SimTest>,
    pub display_wheel: f32,
    pub display_wheel_ready: bool,
    pub demo_drag: Option<f32>,
    pub demo_drag_until: Option<Instant>,
    dirty_since: Option<Instant>,
    pub saved_recently: Option<Instant>,
    last_event_seq: u64,
    next_toast_id: u64,
    applied_accent: String,
    last_applied_epoch: u64,
    last_target: Option<WheelTarget>,
    start: Instant,
    last_frame: Instant,
    tray: Option<Tray>,
}

impl HubApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let state = AppState::load();
        let pal = theme::palette(&state.appearance.accent);
        theme::apply_style(&cc.egui_ctx, pal);

        let hardware = HardwareHandle::start(state.options.auto_connect);
        let snapshot = hardware.snapshot();
        let now = Instant::now();
        let applied_accent = state.appearance.accent.clone();

        Self {
            state,
            hardware,
            snapshot,
            view: View::Overview,
            toasts: Vec::new(),
            profile_editor: None,
            confirm: None,
            test_queue: VecDeque::new(),
            last_test: None,
            test_results: [None; 12],
            seen: SeenInput::default(),
            test_strength: 25,
            test_duration_ms: 1000,
            active_test: None,
            sim_test: None,
            display_wheel: 0.0,
            display_wheel_ready: false,
            demo_drag: None,
            demo_drag_until: None,
            dirty_since: None,
            saved_recently: None,
            last_event_seq: 0,
            next_toast_id: 1,
            applied_accent,
            last_applied_epoch: 0,
            last_target: None,
            start: now,
            last_frame: now,
            tray: Tray::new(cc),
        }
    }

    pub fn palette(&self) -> Palette {
        theme::palette(&self.state.appearance.accent)
    }

    /// Seconds since startup, used for small UI pulse animations.
    pub fn anim_time(&self) -> f32 {
        self.start.elapsed().as_secs_f32()
    }

    // -----------------------------------------------------------------------
    // Notifications and persistence
    // -----------------------------------------------------------------------

    pub fn notify(&mut self, text: impl Into<String>) {
        if !self.state.options.notifications {
            return;
        }
        self.push_toast(text.into(), false);
    }

    pub fn notify_error(&mut self, text: impl Into<String>) {
        if !self.state.options.notifications {
            return;
        }
        self.push_toast(text.into(), true);
    }

    fn push_toast(&mut self, text: String, error: bool) {
        // Collapse identical back-to-back messages.
        if self.toasts.last().is_some_and(|t| t.text == text) {
            return;
        }
        let id = self.next_toast_id;
        self.next_toast_id = self.next_toast_id.wrapping_add(1);
        self.toasts.push(Toast {
            id,
            text,
            error,
            created: Instant::now(),
        });
        if self.toasts.len() > 4 {
            let excess = self.toasts.len() - 4;
            self.toasts.drain(0..excess);
        }
    }

    pub fn mark_edited(&mut self) {
        if self.dirty_since.is_none() {
            self.dirty_since = Some(Instant::now());
        }
        self.saved_recently = None;
    }

    pub fn save_status(&self) -> &'static str {
        if self.dirty_since.is_some() {
            "Saving\u{2026}"
        } else {
            "Saved"
        }
    }

    pub fn flush_save(&mut self) {
        self.dirty_since = None;
        match self.state.save() {
            Ok(()) => {
                self.saved_recently = Some(Instant::now());
            }
            Err(error) => {
                self.notify_error(format!("Could not save settings: {error}"));
            }
        }
    }

    pub fn save_now(&mut self) {
        self.flush_save();
    }

    // -----------------------------------------------------------------------
    // Profile actions
    // -----------------------------------------------------------------------

    pub fn commit_profile(&mut self, profile: &Profile) {
        if self.state.active_profile() != profile {
            *self.state.active_profile_mut() = profile.clone();
            self.mark_edited();
        }
    }

    pub fn select_profile(&mut self, id: &str) {
        if self.state.active_profile_id == id || !self.state.profiles.iter().any(|p| p.id == id) {
            return;
        }
        self.state.active_profile_id = id.to_string();
        self.save_now();
        let name = self.state.active_profile().name.clone();
        self.notify(format!("Profile applied \u{2014} {name}"));
    }

    pub fn reset_active_profile(&mut self) {
        let name = self.state.active_profile().name.clone();
        let profile = self.state.active_profile_mut();
        profile.angle = 900;
        profile.ffb = DEFAULT_FFB;
        profile.damper = DEFAULT_DAMPER;
        profile.spring = DEFAULT_SPRING;
        profile.centering = 100;
        profile.auto_center = true;
        profile.deadzone = 2;
        profile.sensitivity = 50;
        self.save_now();
        self.notify(format!("{name} reset to balanced tuning"));
    }

    pub fn open_new_profile(&mut self) {
        let mut profile = Profile::balanced("", "");
        profile.name = String::new();
        profile.description = String::new();
        profile.icon = "flag".into();
        profile.color = PROFILE_COLORS[self.state.profiles.len() % PROFILE_COLORS.len()].into();
        profile.locked = false;
        self.profile_editor = Some(ProfileEditor {
            profile,
            is_new: true,
            error: None,
        });
    }

    pub fn open_edit_profile(&mut self, id: &str) {
        if let Some(profile) = self.state.profiles.iter().find(|p| p.id == id).cloned() {
            self.profile_editor = Some(ProfileEditor {
                profile,
                is_new: false,
                error: None,
            });
        }
    }

    pub fn duplicate_profile(&mut self, id: &str) {
        let Some(source) = self.state.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let mut copy = source.clone();
        copy.id = self.state.new_profile_id(&format!("{}-copy", source.name));
        copy.name = model::clean_text(&format!("{} Copy", source.name), 32);
        copy.locked = false;
        copy.color = PROFILE_COLORS[self.state.profiles.len() % PROFILE_COLORS.len()].into();
        let name = copy.name.clone();
        self.state.profiles.push(copy);
        self.save_now();
        self.notify(format!("Profile duplicated \u{2014} {name}"));
    }

    pub fn delete_profile(&mut self, id: &str) {
        let Some(index) = self.state.profiles.iter().position(|p| p.id == id) else {
            return;
        };
        if self.state.profiles[index].locked || self.state.profiles.len() <= 1 {
            return;
        }
        let removed = self.state.profiles.remove(index);
        if self.state.active_profile_id == id {
            self.state.active_profile_id = self.state.profiles[0].id.clone();
        }
        self.save_now();
        self.notify(format!("Profile deleted \u{2014} {}", removed.name));
    }

    /// Persist an editor draft. Returns true when the modal should close.
    pub fn submit_profile_editor(&mut self, editor: &mut ProfileEditor) -> bool {
        let name = model::clean_text(&editor.profile.name, 32);
        if name.is_empty() {
            editor.error = Some("Give the profile a name before saving.".into());
            return false;
        }
        editor.profile.name = name;
        editor.profile.description = model::clean_text(&editor.profile.description, 80);

        if editor.is_new {
            let mut profile = editor.profile.clone();
            profile.id = self.state.new_profile_id(&profile.name);
            profile.locked = false;
            let display_name = profile.name.clone();
            self.state.profiles.push(profile);
            self.save_now();
            self.notify(format!("Profile created \u{2014} {display_name}"));
        } else {
            let updated = editor.profile.clone().normalized();
            if let Some(existing) = self
                .state
                .profiles
                .iter_mut()
                .find(|p| p.id == updated.id)
            {
                *existing = updated;
            }
            self.save_now();
        }
        true
    }

    pub fn reset_all(&mut self) {
        self.state = AppState::default().normalized();
        self.stop_test_quietly();
        self.sim_test = None;
        self.demo_drag = None;
        self.demo_drag_until = None;
        self.last_target = None;
        self.last_applied_epoch = 0;
        self.save_now();
        self.notify("All settings reset to factory defaults");
    }

    pub fn import_backup(&mut self, raw: &str) {
        match AppState::from_backup(raw) {
            Ok(state) => {
                self.state = state;
                self.last_target = None;
                self.last_applied_epoch = 0;
                self.save_now();
                self.notify("Configuration imported");
            }
            Err(error) => self.notify_error(error),
        }
    }

    // -----------------------------------------------------------------------
    // Hardware
    // -----------------------------------------------------------------------

    pub fn connect_wheel(&mut self) {
        self.hardware.connect();
    }

    pub fn disconnect_wheel(&mut self) {
        self.hardware.disconnect();
    }

    fn tick_hardware_sync(&mut self) {
        let connected_epoch = match &self.snapshot.connection {
            Connection::Connected { epoch, .. } => Some(*epoch),
            _ => None,
        };
        let Some(epoch) = connected_epoch else {
            self.last_applied_epoch = 0;
            self.last_target = None;
            return;
        };
        let target = WheelTarget::from_state(&self.state);
        let fresh_connection = epoch != self.last_applied_epoch;
        let previous = self.last_target;
        let send_range = fresh_connection || previous.map(|p| p.angle != target.angle).unwrap_or(true);
        let send_gain = fresh_connection || previous.map(|p| p.gain != target.gain).unwrap_or(true);
        let send_center = fresh_connection
            || previous
                .map(|p| p.autocenter != target.autocenter || p.centering != target.centering)
                .unwrap_or(true);
        let send_feel = fresh_connection
            || previous
                .map(|p| {
                    p.feel != target.feel || p.spring != target.spring || p.damper != target.damper
                })
                .unwrap_or(true);

        if send_range {
            self.hardware.set_range(target.angle);
        }
        if send_gain {
            self.hardware.set_gain(target.gain);
        }
        if send_center {
            self.hardware.set_autocenter(target.autocenter, target.centering);
        }
        if send_feel {
            self.hardware
                .apply_feel(target.feel, target.spring, target.damper);
        }
        self.last_applied_epoch = epoch;
        self.last_target = Some(target);
    }

    // -----------------------------------------------------------------------
    // Simulation and display input
    // -----------------------------------------------------------------------

    fn simulated_signal(&self) -> (f32, f32, f32, f32, u32) {
        let t = self.start.elapsed().as_secs_f32();
        let reduce = self.state.options.reduce_motion;
        let now = Instant::now();
        let dragging = self.demo_drag_until.is_some_and(|until| now < until);

        let steer = if dragging {
            self.demo_drag.unwrap_or(0.0)
        } else if reduce {
            self.demo_drag.unwrap_or(0.22)
        } else {
            (0.58 * (t * 0.85).sin() + 0.17 * (t * 2.3 + 0.7).sin()).clamp(-1.0, 1.0)
        };

        if reduce {
            return (steer, 0.42, 0.18, 0.0, 0);
        }

        let gas = (0.52 + 0.38 * (t * 0.62 - 1.1).sin()).clamp(0.0, 1.0);
        let brake = ((0.40 + 0.40 * (t * 0.83 + 2.1).sin())
            * (0.55 + 0.45 * (t * 0.21 + 0.3).sin().abs()))
        .clamp(0.0, 1.0);
        let clutch = (0.45 + 0.45 * (t * 0.37 - 0.6).sin()).clamp(0.0, 1.0);
        let b1 = ((t * 0.45) as u32) % 8;
        let b2 = 8 + (((t * 0.32) as u32 + 3) % 5);
        let buttons = (1u32 << b1) | (1u32 << b2);
        (steer, gas, brake, clutch, buttons)
    }

    pub fn display_input(&self) -> DisplayInput {
        let profile = self.state.active_profile();
        let deadzone = profile.deadzone;
        let sensitivity = profile.sensitivity;

        if self.state.options.demo_input {
            let (steer, gas, brake, clutch, buttons) = self.simulated_signal();
            return DisplayInput {
                wheel: model::shape_input(steer, deadzone, sensitivity),
                wheel_raw: steer,
                gas,
                brake,
                clutch,
                raw_pedals: Some((
                    ((1.0 - gas) * 1023.0).round() as u16,
                    ((1.0 - brake) * 1023.0).round() as u16,
                    ((1.0 - clutch) * 1023.0).round() as u16,
                )),
                pedals_present: true,
                buttons,
                hat: -1,
                simulated: true,
                live: false,
            };
        }

        if self.snapshot.connection.is_connected() && self.snapshot.input.report_count > 0 {
            let input = &self.snapshot.input;
            return DisplayInput {
                wheel: model::shape_input(input.wheel, deadzone, sensitivity),
                wheel_raw: input.wheel,
                gas: input.gas,
                brake: input.brake,
                clutch: input.clutch,
                raw_pedals: Some((input.gas_raw, input.brake_raw, input.clutch_raw)),
                pedals_present: input.pedals_present,
                buttons: input.buttons,
                hat: input.hat,
                simulated: false,
                live: true,
            };
        }

        DisplayInput::default()
    }

    /// Returns (steering in -1..=1, extra visual wobble in degrees) for the
    /// wheel illustration. Real tests move the physical wheel through input
    /// reports; simulated tests add a visual wobble instead.
    pub fn visual_wheel(&self) -> (f32, f32) {
        let input = self.display_input();
        let mut wobble = 0.0f32;
        if let Some(test) = &self.sim_test {
            let t = test.started.elapsed().as_secs_f32();
            let total = test.duration.as_secs_f32().max(0.1) + 0.25;
            if t < total {
                let progress = (t / total).clamp(0.0, 1.0);
                let envelope = (1.0 - progress).powf(1.2) * (test.strength as f32 / 60.0).clamp(0.0, 1.0);
                let wave = |period: f32| (std::f32::consts::TAU * t / period).sin();
                wobble = match test.kind {
                    TestKind::PullLeft => -26.0 * envelope,
                    TestKind::PullRight => 26.0 * envelope,
                    TestKind::RampLeft => -26.0 * progress,
                    TestKind::RampRight => 26.0 * progress,
                    TestKind::Square => 14.0 * wave(0.3).signum() * envelope,
                    TestKind::Rumble => 4.0 * wave(0.05),
                    TestKind::Spring | TestKind::Damper => 15.0 * envelope * wave(0.55),
                    _ => 17.0 * envelope * wave(0.3),
                };
            }
        }
        (input.wheel, wobble)
    }

    pub fn start_test(&mut self, kind: TestKind) {
        let strength = self.test_strength.clamp(5, 60);
        let duration = kind.duration_ms(self.test_duration_ms);
        self.last_test = Some(kind);
        if self.state.options.demo_input {
            self.sim_test = Some(SimTest {
                kind,
                started: Instant::now(),
                duration: Duration::from_millis(duration as u64),
                strength,
            });
            self.notify(format!(
                "Simulating {} at {}% for {:.1} s",
                kind.label(),
                strength,
                duration as f32 / 1000.0
            ));
        } else if self.snapshot.connection.is_connected() {
            self.hardware.test(kind, strength, self.test_duration_ms);
            self.active_test = Some((kind, Instant::now()));
        } else {
            self.notify_error(
                "No wheel connected. Connect a supported wheel or enable Simulated input in Settings.",
            );
        }
    }

    pub fn stop_test(&mut self) {
        self.test_queue.clear();
        if self.state.options.demo_input {
            if self.sim_test.take().is_some() {
                self.notify("Simulated force test stopped");
            }
        } else {
            self.active_test = None;
            self.hardware.stop_test();
        }
    }

    pub fn test_running(&mut self) -> Option<TestKind> {
        if let Some(test) = &self.sim_test {
            if test.started.elapsed() <= test.duration + Duration::from_millis(250) {
                return Some(test.kind);
            }
            self.sim_test = None;
            return None;
        }
        if let Some((kind, started)) = self.active_test {
            if started.elapsed()
                <= Duration::from_millis(kind.duration_ms(self.test_duration_ms) as u64 + 300)
            {
                return Some(kind);
            }
            self.active_test = None;
        }
        None
    }

    pub fn can_test(&self) -> bool {
        self.state.options.demo_input || self.snapshot.connection.is_connected()
    }

    fn track_seen_input(&mut self) {
        let input = self.display_input();
        if !input.has_signal() {
            return;
        }
        let seen = &mut self.seen;
        seen.buttons |= input.buttons;
        if (0..8).contains(&input.hat) {
            seen.hat |= 1 << input.hat;
        }
        seen.left = seen.left.max(-input.wheel_raw);
        seen.right = seen.right.max(input.wheel_raw);
        for (peak, now) in seen.pedals.iter_mut().zip([input.gas, input.brake, input.clutch]) {
            *peak = peak.max(now);
        }
    }

    /// Closing the window hides it in the tray; "Quit" in the tray menu exits.
    fn handle_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = &self.tray else { return };
        tray.set_profile(&self.state.active_profile().name);
        if tray::quit_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if self.state.options.close_to_tray
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            tray.hide_window();
            self.stop_test_quietly();
            if self.dirty_since.is_some() {
                self.flush_save();
            }
        }
    }

    fn stop_test_quietly(&mut self) {
        if self.test_running().is_some() {
            self.stop_test();
        }
        self.test_queue.clear();
    }

    /// Rotation limit of the connected wheel, or 1080 when none is connected.
    pub fn max_range(&self) -> u16 {
        self.snapshot
            .connection
            .details()
            .map_or(model::MAX_ANGLE, |info| info.model.max_range)
    }

    /// Profile rotation after applying the connected wheel's limit.
    pub fn effective_range(&self) -> u16 {
        self.state.active_profile().angle.min(self.max_range())
    }

    /// Number of buttons the connected wheel reports.
    pub fn button_count(&self) -> u32 {
        match self.snapshot.connection.details() {
            Some(info) if !self.state.options.demo_input => info.model.buttons,
            _ => 13,
        }
    }

    pub fn connection_dot(&self, _pal: Palette) -> egui::Color32 {
        match &self.snapshot.connection {
            Connection::Connected { .. } => theme::SUCCESS,
            Connection::Searching { .. } => theme::WARNING,
            Connection::Error { .. } => theme::DANGER,
            Connection::Idle => theme::MUTED_2,
        }
    }

    pub fn topbar_connection_text(&self) -> String {
        match &self.snapshot.connection {
            Connection::Connected { info, .. } => {
                format!("{} \u{00b7} connected", short_model(&info.name))
            }
            Connection::Searching { .. } => "Searching for a wheel\u{2026}".into(),
            Connection::Error { .. } => "HID connection error".into(),
            Connection::Idle => "Wheel disconnected".into(),
        }
    }

    pub fn mode_title(&self) -> String {
        if self.state.options.demo_input {
            "Simulated input".into()
        } else {
            match &self.snapshot.connection {
                Connection::Connected { .. } => "Real hardware mode".into(),
                Connection::Searching { .. } => "Searching for wheel".into(),
                Connection::Error { .. } => "Hardware error".into(),
                Connection::Idle => "Real hardware mode".into(),
            }
        }
    }

    pub fn mode_description(&self) -> String {
        if self.state.options.demo_input {
            return "Input and force tests are simulated in the app. Turn off Simulated input in Settings to use the wheel."
                .into();
        }
        match &self.snapshot.connection {
            Connection::Connected { .. } => {
                "Live input and settings are exchanged with the wheel over USB.".into()
            }
            Connection::Searching { detail } => detail.clone(),
            Connection::Error { message } => format!("HID error: {message}"),
            Connection::Idle => {
                "Wheel is disconnected. Use Connect to scan for it, or turn on Simulated input in Settings."
                    .into()
            }
        }
    }
}

pub fn short_model(name: &str) -> &str {
    // "Thrustmaster T300 RS" -> "T300 RS"
    name.strip_prefix("Thrustmaster ").unwrap_or(name)
}

impl eframe::App for HubApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keep the theme accent in sync with the stored option.
        if self.applied_accent != self.state.appearance.accent {
            self.applied_accent = self.state.appearance.accent.clone();
            let pal = self.palette();
            theme::apply_style(ctx, pal);
        }

        // Debounced save.
        if self
            .dirty_since
            .is_some_and(|since| since.elapsed() >= Duration::from_millis(380))
        {
            self.flush_save();
        }

        // Pull the latest hardware snapshot and surface worker events.
        let snapshot = self.hardware.snapshot();
        if snapshot.event_seq != self.last_event_seq {
            self.last_event_seq = snapshot.event_seq;
            if !snapshot.last_event.is_empty() {
                if snapshot.last_event_error {
                    let message = snapshot.last_event.clone();
                    self.notify_error(message);
                } else {
                    let message = snapshot.last_event.clone();
                    self.notify(message);
                }
            }
        }
        self.snapshot = snapshot;

        // Apply profile settings to the wheel when needed.
        self.tick_hardware_sync();

        // Update smoothed wheel position.
        let target = self.display_input().wheel;
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.0, 0.1);
        self.last_frame = now;
        if self.state.options.reduce_motion || !self.display_wheel_ready {
            self.display_wheel = target;
            self.display_wheel_ready = true;
        } else {
            let k = 1.0 - (-dt * 16.0).exp();
            self.display_wheel += (target - self.display_wheel) * k;
            if (target - self.display_wheel).abs() < 0.001 {
                self.display_wheel = target;
            }
        }

        // Expire transient UI state.
        if self.sim_test.as_ref().is_some_and(|test| {
            test.started.elapsed() > test.duration + Duration::from_millis(250)
        }) {
            self.sim_test = None;
        }
        // "Run all" moves on once the previous test has been answered.
        let answered = self.last_test.is_none_or(|last| {
            TestKind::ALL
                .iter()
                .position(|k| *k == last)
                .is_some_and(|i| self.test_results[i].is_some())
        });
        if self.test_running().is_none() && answered {
            if let Some(kind) = self.test_queue.pop_front() {
                if self.can_test() {
                    self.start_test(kind);
                } else {
                    self.test_queue.clear();
                }
            }
        }
        self.track_seen_input();
        self.handle_tray(ctx);
        if self.demo_drag_until.is_some_and(|until| now >= until) {
            self.demo_drag_until = None;
        }

        let pal = self.palette();
        self.root_ui(ctx, pal);

        // Repaint cadence.
        let live = self.snapshot.connection.is_connected() || self.state.options.demo_input;
        let busy = live
            || self.sim_test.is_some()
            || self.active_test.is_some()
            || self.dirty_since.is_some()
            || !self.toasts.is_empty()
            || self.profile_editor.is_some()
            || self.confirm.is_some();
        ctx.request_repaint_after(Duration::from_millis(if busy { 16 } else { 150 }));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty_since.is_some() {
            self.flush_save();
        }
    }
}
