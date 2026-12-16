//! Overview dashboard: active profile, wheel connection, live input monitor
//! and quick tuning controls.

use super::widgets::{self, ValueKind};
use super::{card_head, hint_text, split_widths};
use crate::app::{short_model, DisplayInput, HubApp, View};
use crate::hardware::Connection;
use crate::icons::Icon;
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};

impl HubApp {
    pub fn overview_ui(&mut self, ui: &mut Ui, pal: Palette) {
        let mut open_test = false;
        let mut go_wheel = false;
        let mut go_profiles = false;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Overview")
                        .font(theme::bold(28.0))
                        .color(theme::TEXT),
                );
                ui.add_space(1.0);
                ui.label(
                    RichText::new(
                        "Fine-tune your racing wheel, monitor live inputs, and switch driving profiles.",
                    )
                    .font(theme::regular(13.5))
                    .color(theme::MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_text_button(
                    ui,
                    Icon::Play,
                    "Test force feedback",
                    pal.accent,
                    false,
                    true,
                    186.0,
                )
                .clicked()
                {
                    open_test = true;
                }
            });
        });
        ui.add_space(14.0);

        // Hero card.
        let (accent, profile_name, profile_desc, angle, ffb, sensitivity, icon_name) = {
            let p = self.state.active_profile();
            (
                pal.accent,
                p.name.clone(),
                p.description.clone(),
                p.angle.min(self.max_range()),
                p.ffb,
                p.sensitivity,
                p.icon.clone(),
            )
        };
        let wheel_value = self.display_wheel;
        let (_, wobble) = self.visual_wheel();
        let reduce_motion = self.state.options.reduce_motion;
        let glow = if reduce_motion {
            0.22
        } else {
            (0.22 + 0.78 * wheel_value.abs()).min(1.0)
        };
        let hero_fill = theme::PANEL;

        egui::Frame::new()
            .fill(hero_fill)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(22))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let total_w = ui.available_width();
                let stage = 214.0;
                let left_w = (total_w - stage - 12.0).max(260.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 214.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(left_w);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 9.0;
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                ui.painter().rect_filled(
                                    r,
                                    CornerRadius::same(8),
                                    theme::alpha(theme::parse_hex_color(
                                        &self.state.active_profile().color,
                                    ), 30),
                                );
                                crate::icons::draw_icon(
                                    ui.painter(),
                                    crate::icons::profile_icon(&icon_name),
                                    Rect::from_center_size(r.center(), Vec2::splat(17.0)),
                                    theme::parse_hex_color(&self.state.active_profile().color),
                                );
                                ui.label(
                                    RichText::new(&profile_name)
                                        .font(theme::bold(25.0))
                                        .color(theme::TEXT),
                                );
                            });
                            ui.add_space(2.0);
                            let desc_text = if profile_desc.is_empty() {
                                "No description provided."
                            } else {
                                profile_desc.as_str()
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(desc_text)
                                        .font(theme::regular(13.0))
                                        .color(theme::TEXT_2),
                                )
                                .wrap(),
                            );
                            ui.add_space(12.0);

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 26.0;
                                hero_stat(ui, "Rotation", &format!("{angle}\u{00b0}"));
                                hero_stat(ui, "FFB strength", &format!("{ffb}%"));
                                hero_stat(ui, "Sensitivity", &format!("{sensitivity}%"));
                            });

                            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if widgets::icon_text_button(
                                        ui,
                                        Icon::Wheel,
                                        "Tune wheel",
                                        accent,
                                        true,
                                        true,
                                        130.0,
                                    )
                                    .clicked()
                                    {
                                        go_wheel = true;
                                    }
                                    if widgets::icon_text_button(
                                        ui,
                                        Icon::Layers,
                                        "Profiles",
                                        accent,
                                        false,
                                        true,
                                        116.0,
                                    )
                                    .clicked()
                                    {
                                        go_profiles = true;
                                    }
                                });
                            });
                        },
                    );

                    // Wheel illustration.
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(stage, stage), Sense::hover());
                    let painter = ui.painter();
                    let radius = stage * 0.42;
                    let angle_deg = (wheel_value.clamp(-1.0, 1.0) * 145.0) + wobble;
                    widgets::paint_wheel(
                        painter,
                        rect.center(),
                        radius,
                        angle_deg,
                        pal,
                        glow,
                        wobble,
                    );
                });
            });

        ui.add_space(16.0);

        // Connection + input monitor cards side by side.
        let gap = 16.0;
        let (left_w, right_w) = split_widths(ui, gap, 0.46);
        let input = self.display_input();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(left_w);
                    self.device_health_card(ui, pal);
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_w);
                    self.input_monitor_card(ui, pal, &input);
                },
            );
        });

        ui.add_space(16.0);
        self.quick_tune_card(ui, pal);

        if open_test {
            self.view = View::Test;
        }
        if go_wheel {
            self.view = View::Wheel;
        }
        if go_profiles {
            self.view = View::Profiles;
        }
    }

    fn device_health_card(&mut self, ui: &mut Ui, pal: Palette) {
        widgets::card(ui, |ui| {
            let (badge_text, badge_fg, badge_bg, badge_dot) = match &self.snapshot.connection {
                Connection::Connected { .. } => (
                    "Online",
                    theme::SUCCESS,
                    theme::alpha(theme::SUCCESS, 22),
                    Some(theme::SUCCESS),
                ),
                Connection::Searching { .. } => (
                    "Searching",
                    theme::WARNING,
                    theme::alpha(theme::WARNING, 22),
                    Some(theme::WARNING),
                ),
                Connection::Error { .. } => (
                    "HID error",
                    theme::DANGER,
                    theme::alpha(theme::DANGER, 22),
                    Some(theme::DANGER),
                ),
                Connection::Idle => (
                    "Offline",
                    theme::MUTED,
                    theme::PANEL_3,
                    Some(theme::MUTED_2),
                ),
            };
            card_head(
                ui,
                "Device health",
                "USB connection and device details",
                |ui| {
                    widgets::pill_with_dot(ui, badge_text, badge_fg, badge_bg, badge_dot.unwrap_or(theme::MUTED));
                },
            );
            ui.add_space(10.0);

            let (model, usb, protocol, reports) = match &self.snapshot.connection {
                Connection::Connected { info, .. } => (
                    info.name.clone(),
                    format!("{} \u{00b7} {} B output", info.usb_id(), info.payload_len),
                    info.mode.clone(),
                    format!("{} received", self.snapshot.input.report_count),
                ),
                Connection::Searching { .. } => (
                    "Not detected yet".to_string(),
                    "\u{2014}".to_string(),
                    "\u{2014}".to_string(),
                    "\u{2014}".to_string(),
                ),
                Connection::Error { message } => (
                    "Not available".to_string(),
                    "\u{2014}".to_string(),
                    message.clone(),
                    "\u{2014}".to_string(),
                ),
                Connection::Idle => (
                    "Not connected".to_string(),
                    "\u{2014}".to_string(),
                    "\u{2014}".to_string(),
                    "\u{2014}".to_string(),
                ),
            };

            widgets::status_row(
                ui,
                "Wheel",
                short_model_or_full(&model),
                Some(self.connection_dot(pal)),
            );
            widgets::status_row(ui, "USB device", &usb, None);
            widgets::status_row(ui, "Protocol mode", &protocol, None);
            widgets::status_row(ui, "Input reports", &reports, None);
            let firmware = self
                .snapshot
                .connection
                .details()
                .map_or("\u{2014}".to_string(), |info| info.firmware());
            widgets::status_row(ui, "Firmware", &firmware, None);

            ui.add_space(8.0);
            let hint = match &self.snapshot.connection {
                Connection::Searching { detail } => detail.as_str(),
                _ => "Use Thrustmaster's official tools for firmware updates.",
            };
            hint_text(ui, hint);
        });
    }

    fn quick_tune_card(&mut self, ui: &mut Ui, pal: Palette) {
        let mut go_wheel = false;
        let mut profile = self.state.active_profile().clone();
        let max_range = self.max_range();
        let marks = [0.0f32];

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Quick tune",
                "Changes are auto-saved to the active profile.",
                |ui| {
                    if widgets::ghost_button(ui, "All wheel settings \u{2192}", pal.accent_2).clicked()
                    {
                        go_wheel = true;
                    }
                },
            );
            ui.add_space(10.0);

            ui.columns(3, |cols| {
                let col = &mut cols[0];
                let mut angle = profile.angle.min(max_range);
                if widgets::slider_u16(
                    col,
                    "Rotation angle",
                    &mut angle,
                    270..=max_range,
                    30,
                    pal.accent,
                    ValueKind::Degrees,
                    &marks,
                    true,
                ) {
                    profile.angle = angle;
                }
                hint_text(col, "Lock-to-lock rotation sent to the wheel.");

                let col = &mut cols[1];
                widgets::slider_u8(
                    col,
                    "Force feedback strength",
                    &mut profile.ffb,
                    0..=100,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &marks,
                    true,
                );
                hint_text(col, "Overall motor force (USB HID gain).");

                let col = &mut cols[2];
                widgets::slider_u8(
                    col,
                    "Steering deadzone (monitor)",
                    &mut profile.deadzone,
                    0..=20,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &marks,
                    true,
                );
                hint_text(
                    col,
                    "Display shaping only \u{2014} does not change game input.",
                );
            });
        });

        self.commit_profile(&profile);
        if go_wheel {
            self.view = View::Wheel;
        }
    }

    fn input_monitor_card(&mut self, ui: &mut Ui, pal: Palette, input: &DisplayInput) {
        let range = self.effective_range();
        widgets::card(ui, |ui| {
            let (badge_text, badge_fg, badge_bg, badge_dot, subtitle) = if input.simulated {
                (
                    "Simulated",
                    theme::WARNING,
                    theme::alpha(theme::WARNING, 22),
                    theme::WARNING,
                    "Simulated preview \u{2014} nothing is read from hardware".to_string(),
                )
            } else if input.live {
                (
                    "Live HID",
                    theme::SUCCESS,
                    theme::alpha(theme::SUCCESS, 22),
                    theme::SUCCESS,
                    "Live input report stream from the wheel".to_string(),
                )
            } else {
                (
                    "No signal",
                    theme::MUTED,
                    theme::PANEL_3,
                    theme::MUTED_2,
                    "Connect a wheel or enable Simulated input in Settings".to_string(),
                )
            };

            card_head(ui, "Input monitor", &subtitle, |ui| {
                widgets::pill_with_dot(ui, badge_text, badge_fg, badge_bg, badge_dot);
            });
            ui.add_space(10.0);

            let degrees_text = if input.has_signal() {
                format_steering(input.wheel, range)
            } else {
                "--".to_string()
            };

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Steering angle")
                        .font(theme::medium(12.5))
                        .color(theme::TEXT_2),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(degrees_text)
                            .font(theme::display_bold(26.0))
                            .color(if input.has_signal() {
                                pal.accent_2
                            } else {
                                theme::MUTED_2
                            }),
                    );
                });
            });
            ui.add_space(2.0);
            steer_meter(ui, if input.has_signal() { input.wheel } else { 0.0 }, pal.accent);
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("in-app monitor value")
                            .font(theme::regular(10.5))
                            .color(theme::MUTED_2),
                    );
                });
            });
            ui.add_space(6.0);

            let pedals_ok = input.has_signal();
            widgets::mini_pedal_row(ui, "Clutch", input.clutch, theme::WARNING, pedals_ok);
            widgets::mini_pedal_row(
                ui,
                "Brake",
                input.brake,
                Color32::from_rgb(255, 86, 110),
                pedals_ok,
            );
            widgets::mini_pedal_row(ui, "Throttle", input.gas, theme::SUCCESS, pedals_ok);

            if input.live && !input.pedals_present {
                ui.add_space(4.0);
                hint_text(
                    ui,
                    "No pedal press seen yet. Press each pedal once to check the connection.",
                );
            } else if !input.has_signal() {
                ui.add_space(4.0);
                hint_text(
                    ui,
                    "No wheel data is available. The monitor stays empty instead of showing simulated values.",
                );
            } else if input.simulated {
                ui.add_space(4.0);
                hint_text(
                    ui,
                    "Simulated demo signal. Disable Simulated input in Settings to monitor the real wheel.",
                );
            }
        });
    }
}

fn short_model_or_full(name: &str) -> &str {
    if name == "Not connected" || name == "Not detected yet" || name == "Not available" {
        name
    } else {
        short_model(name)
    }
}

fn hero_stat(ui: &mut Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::medium(11.5))
                .color(theme::MUTED),
        );
        ui.add_space(-2.0);
        ui.label(
            RichText::new(value)
                .font(theme::display_bold(22.0))
                .color(theme::TEXT),
        );
    });
}

/// Bipolar steering meter centered on zero. `value` is -1..=1.
pub fn steer_meter(ui: &mut Ui, value: f32, accent: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let painter = ui.painter();
    let pad = 7.0;
    let left = rect.left() + pad;
    let right = rect.right() - pad;
    let center_x = (left + right) / 2.0;
    let half = (right - left) / 2.0;
    let cy = rect.center().y;
    let track = Rect::from_min_max(Pos2::new(left, cy - 3.5), Pos2::new(right, cy + 3.5));
    painter.rect_filled(track, CornerRadius::same(4), theme::PANEL_3);
    // Center and quarter ticks.
    for f in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
        let x = center_x + half * f;
        let h = if f == 0.0 { 9.0 } else { 5.0 };
        painter.line_segment(
            [Pos2::new(x, cy - h), Pos2::new(x, cy + h)],
            Stroke::new(1.0_f32, theme::alpha(theme::TEXT, if f == 0.0 { 70 } else { 30 })),
        );
    }
    let v = value.clamp(-1.0, 1.0);
    let knob_x = center_x + half * v;
    if v.abs() > 0.004 {
        let fill = Rect::from_min_max(
            Pos2::new(knob_x.min(center_x), cy - 3.5),
            Pos2::new(knob_x.max(center_x), cy + 3.5),
        );
        painter.rect_filled(fill, CornerRadius::same(4), accent);
    }
    painter.circle_filled(Pos2::new(knob_x, cy), 6.2, Color32::from_black_alpha(90));
    painter.circle_filled(Pos2::new(knob_x, cy), 5.6, Color32::from_rgb(242, 248, 255));
    painter.circle_stroke(Pos2::new(knob_x, cy), 5.6, Stroke::new(2.0_f32, accent));
}

/// Format steering in degrees for the given configured range.
pub fn steering_degrees(shaped: f32, range_deg: u16) -> f32 {
    shaped.clamp(-1.0, 1.0) * (range_deg as f32 / 2.0)
}

pub fn format_steering(shaped: f32, range_deg: u16) -> String {
    let deg = steering_degrees(shaped, range_deg).round() as i32;
    if deg == 0 {
        "0\u{00b0}".to_string()
    } else if deg > 0 {
        format!("+{deg}\u{00b0}")
    } else {
        format!("{deg}\u{00b0}")
    }
}
