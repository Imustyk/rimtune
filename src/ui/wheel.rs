//! Wheel & force-feedback tuning page plus the force-test dialog.

use super::overview::{format_steering, steer_meter};
use super::widgets::{self, ValueKind};
use super::{card_head, hint_text, modal_frame, split_widths};
use crate::app::HubApp;
use crate::hardware::{Connection, TestKind};
use crate::icons::Icon;
use crate::model::{self, Profile};
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, RichText, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2,
};
use std::time::{Duration, Instant};

const ANGLE_PRESETS: [(u16, &str); 4] = [
    (270, "270\u{00b0}"),
    (540, "540\u{00b0}"),
    (900, "900\u{00b0}"),
    (1080, "1080\u{00b0}"),
];

impl HubApp {
    pub fn wheel_ui(&mut self, ui: &mut Ui, pal: Palette) {
        let mut open_test = false;
        let mut reset = false;
        let profile_name = self.state.active_profile().name.clone();
        let input = self.display_input();

        // Header.
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 290.0).max(200.0));
                ui.label(
                    RichText::new("Wheel & force feedback")
                        .font(theme::bold(28.0))
                        .color(theme::TEXT),
                );
                ui.add_space(1.0);
                ui.label(
                    RichText::new(format!(
                        "Dial in rotation, feedback strength and steering feel for the active profile: {profile_name}."
                    ))
                    .font(theme::regular(13.5))
                    .color(theme::MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if widgets::icon_text_button(
                    ui,
                    Icon::Play,
                    "Test FFB",
                    pal.accent,
                    true,
                    true,
                    118.0,
                )
                .clicked()
                {
                    open_test = true;
                }
                if widgets::icon_text_button(
                    ui,
                    Icon::Rotate,
                    "Reset profile",
                    pal.accent,
                    false,
                    true,
                    146.0,
                )
                .clicked()
                {
                    reset = true;
                }
            });
        });
        ui.add_space(14.0);

        let gap = 16.0;
        let (left_w, right_w) = split_widths(ui, gap, 0.5);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(left_w);
                    self.wheel_stage_card(ui, pal, &input);
                    ui.add_space(gap);
                    self.monitor_curve_card(ui, pal, &input);
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_w);
                    self.wheel_controls_card(ui, pal);
                },
            );
        });

        if open_test {
            self.test_open = true;
        }
        if reset {
            self.reset_active_profile();
        }
    }

    fn wheel_stage_card(&mut self, ui: &mut Ui, pal: Palette, input: &crate::app::DisplayInput) {
        let demo = self.state.options.demo_input;
        let reduce = self.state.options.reduce_motion;
        let range = self.effective_range();
        let (badge_text, badge_fg, badge_bg, badge_dot, subtitle) = if demo {
            (
                "Simulated",
                theme::WARNING,
                theme::alpha(theme::WARNING, 22),
                theme::WARNING,
                if reduce {
                    "Simulated wheel input with reduced motion".to_string()
                } else {
                    "Simulated wheel input \u{2014} drag the wheel to steer".to_string()
                },
            )
        } else if input.live {
            (
                "Live HID",
                theme::SUCCESS,
                theme::alpha(theme::SUCCESS, 22),
                theme::SUCCESS,
                "Steering follows the report 0x07 input stream".to_string(),
            )
        } else if matches!(self.snapshot.connection, Connection::Connected { .. }) {
            (
                "Waiting",
                theme::WARNING,
                theme::alpha(theme::WARNING, 22),
                theme::WARNING,
                "Connected, waiting for the first input report".to_string(),
            )
        } else {
            (
                "No signal",
                theme::MUTED,
                theme::PANEL_3,
                theme::MUTED_2,
                "No wheel data \u{2014} connect a wheel or enable Simulated input"
                    .to_string(),
            )
        };
        let (_, wobble) = self.visual_wheel();
        let button_count = self.button_count();
        let (saved_text, strength_now) = (self.save_status(), self.state.active_profile().ffb);

        widgets::card(ui, |ui| {
            card_head(ui, "Live wheel", &subtitle, |ui| {
                widgets::pill_with_dot(ui, badge_text, badge_fg, badge_bg, badge_dot);
            });
            ui.add_space(8.0);

            let stage = (ui.available_width() - 4.0).clamp(220.0, 336.0);
            let sense = if demo {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            };
            let size = Vec2::splat(stage);
            let pad_x = ((ui.available_width() - stage) / 2.0).max(0.0);
            let (rect, response) = ui.allocate_exact_size(size, sense);
            let rect = rect.translate(Vec2::new(pad_x, 0.0));

            if demo {
                if response.drag_started() {
                    self.demo_drag = Some(input.wheel_raw);
                }
                if response.dragged() {
                    let base = self.demo_drag.unwrap_or(input.wheel_raw);
                    self.demo_drag = Some((base + response.drag_delta().x * 0.006).clamp(-1.0, 1.0));
                    self.demo_drag_until = Some(Instant::now() + Duration::from_secs(3));
                }
                let cursor = if response.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                };
                response.on_hover_cursor(cursor);
            }

            let wheel_value = self.display_wheel;
            let glow = if reduce {
                0.22
            } else {
                (0.22 + 0.78 * wheel_value.abs()).min(1.0)
            };
            let painter = ui.painter();
            let radius = stage * 0.40;
            widgets::paint_wheel(
                painter,
                rect.center(),
                radius,
                wheel_value * 145.0 + wobble,
                pal,
                glow,
                wobble,
            );

            ui.add_space(2.0);
            ui.vertical_centered(|ui| {
                let hint = if demo {
                    if reduce {
                        "Reduced motion is on \u{2014} simulated steering stays still unless you drag."
                    } else {
                        "Drag the wheel left or right to test simulated steering."
                    }
                } else if input.live {
                    "In-app monitor value \u{2014} raw axis is shaped only for this display."
                } else {
                    "This follows your wheel once live input reports arrive."
                };
                ui.label(
                    RichText::new(hint)
                        .font(theme::regular(11.0))
                        .color(theme::MUTED),
                );
            });
            ui.add_space(6.0);

            // Big readout.
            let has_signal = input.has_signal();
            let deg_text = if has_signal {
                format_steering(input.wheel, range)
            } else {
                "--".to_string()
            };
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(deg_text)
                        .font(theme::display_bold(38.0))
                        .color(if has_signal {
                            theme::TEXT
                        } else {
                            theme::MUTED_2
                        }),
                );
                ui.add_space(-4.0);
                ui.label(
                    RichText::new(format!(
                        "Steering angle  \u{00b7}  {range}\u{00b0} range  \u{00b7}  FFB {strength_now}%"
                    ))
                    .font(theme::medium(11.5))
                    .color(theme::MUTED),
                );
            });
            ui.add_space(4.0);
            steer_meter(ui, if has_signal { input.wheel } else { 0.0 }, pal.accent);
            ui.add_space(1.0);
            let half = range / 2;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("-{half}\u{00b0}"))
                        .font(theme::medium(10.5))
                        .color(theme::MUTED_2),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("+{half}\u{00b0}"))
                            .font(theme::medium(10.5))
                            .color(theme::MUTED_2),
                    );
                    ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                        ui.label(
                            RichText::new("Center")
                                .font(theme::medium(10.5))
                                .color(theme::MUTED_2),
                        );
                    });
                });
            });

            widgets::divider(ui);

            ui.horizontal(|ui| {
                widgets::eyebrow(ui, "Wheel buttons", theme::MUTED);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let dpad = if has_signal {
                        format!("D-pad: {}", hat_label(input.hat))
                    } else {
                        "D-pad: --".to_string()
                    };
                    ui.label(
                        RichText::new(dpad)
                            .font(theme::medium(11.0))
                            .color(theme::MUTED),
                    );
                });
            });
            ui.add_space(4.0);
            widgets::button_leds(
                ui,
                if has_signal { input.buttons } else { 0 },
                button_count,
                pal.accent,
            );
            let _ = saved_text;
        });
    }

    fn wheel_controls_card(&mut self, ui: &mut Ui, pal: Palette) {
        let mut profile = self.state.active_profile().clone();
        let mut hold_feel = self.state.options.hold_feel;
        let saved_text = self.save_status();
        let demo = self.state.options.demo_input;
        let connected = self.snapshot.connection.is_connected();
        let marks: [f32; 0] = [];
        let center_marks = [50.0f32];
        let mut hold_changed = false;
        let max_range = self.max_range();

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Force feedback & steering",
                "Auto-saved to the active profile.",
                |ui| {
                    ui.label(
                        RichText::new(saved_text)
                            .font(theme::medium(11.5))
                            .color(pal.accent_2),
                    );
                },
            );

            if !connected {
                ui.add_space(8.0);
                widgets::notice(
                    ui,
                    Icon::Info,
                    "Wheel not connected \u{2014} changes are saved and applied automatically when it connects.",
                    theme::TEXT_2,
                    pal.accent,
                );
            }

            ui.add_space(12.0);
            widgets::eyebrow(ui, "Rotation & gain", theme::MUTED);
            ui.add_space(6.0);
            let mut angle = profile.angle.min(max_range);
            if widgets::slider_u16(
                ui,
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
            let presets: Vec<_> = ANGLE_PRESETS
                .iter()
                .copied()
                .filter(|(a, _)| *a <= max_range)
                .collect();
            if let Some(angle) = widgets::chips(ui, &presets, angle, pal.accent) {
                profile.angle = angle;
            }
            hint_text(
                ui,
                "Maximum lock-to-lock rotation sent to the wheel as its steering range.",
            );
            ui.add_space(10.0);

            widgets::slider_u8(
                ui,
                "Force feedback strength",
                &mut profile.ffb,
                0..=100,
                1,
                pal.accent,
                ValueKind::Percent,
                &marks,
                true,
            );
            hint_text(
                ui,
                "Overall strength of force feedback effects delivered by the motor (USB HID gain).",
            );

            widgets::divider(ui);

            widgets::eyebrow(ui, "Wheel feel layer", theme::MUTED);
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                let col = &mut cols[0];
                widgets::slider_u8(
                    col,
                    "Damper",
                    &mut profile.damper,
                    0..=100,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &marks,
                    true,
                );
                hint_text(col, "Resistance against quick wheel movement.");

                let col = &mut cols[1];
                widgets::slider_u8(
                    col,
                    "Spring",
                    &mut profile.spring,
                    0..=100,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &marks,
                    true,
                );
                hint_text(col, "Self-centering force toward the middle.");
            });
            ui.add_space(6.0);
            let hold_sub = if hold_feel {
                "On: the wheel actively resists quick movement and pulls toward center using the values above."
            } else {
                "Off: values are saved but not applied. Turn on to keep spring & damper active on the wheel."
            };
            if widgets::toggle_row(
                ui,
                "Hold spring & damper on the wheel",
                hold_sub,
                &mut hold_feel,
                pal.accent,
            ) {
                hold_changed = true;
            }

            widgets::divider(ui);

            widgets::eyebrow(ui, "Steering monitor shaping", theme::MUTED);
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                let col = &mut cols[0];
                widgets::slider_u8(
                    col,
                    "Deadzone",
                    &mut profile.deadzone,
                    0..=20,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &marks,
                    true,
                );
                hint_text(col, "Ignores tiny movements near center (display only).");

                let col = &mut cols[1];
                widgets::slider_u8(
                    col,
                    "Sensitivity",
                    &mut profile.sensitivity,
                    0..=100,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &center_marks,
                    true,
                );
                hint_text(col, "Shapes response curve for the in-app readout.");
            });
            ui.add_space(2.0);
            widgets::notice(
                ui,
                Icon::Shield,
                "Monitor only: deadzone and sensitivity shape the steering readout inside Thrustmaster Hub. They do not change the wheel's USB output or the data games receive.",
                theme::TEXT_2,
                pal.accent,
            );

            widgets::divider(ui);

            widgets::eyebrow(ui, "Auto-center", theme::MUTED);
            ui.add_space(4.0);
            if widgets::toggle_row(
                ui,
                "Auto-center",
                "Gently return the wheel to center when released. Sent to the wheel as its auto-center effect.",
                &mut profile.auto_center,
                pal.accent,
            ) {
                // The changed flag is applied through the local copy below.
            }
            ui.add_space(6.0);
            widgets::slider_u8(
                ui,
                "Auto-center strength",
                &mut profile.centering,
                0..=100,
                1,
                pal.accent,
                ValueKind::Percent,
                &marks,
                profile.auto_center,
            );
            if !profile.auto_center {
                hint_text(ui, "Auto-center is off; strength is kept for when you turn it back on.");
            } else if demo {
                hint_text(ui, "Sent to the wheel when one is connected, even in simulated input mode.");
            } else {
                hint_text(ui, "Strength of the wheel's built-in auto-center effect.");
            }
        });

        self.commit_profile(&profile);
        if hold_changed {
            self.state.options.hold_feel = hold_feel;
            self.mark_edited();
            if hold_feel {
                self.notify("Wheel feel layer enabled \u{2014} spring & damper stay active on the wheel");
            } else {
                self.notify("Wheel feel layer disabled");
            }
        }
    }

    fn monitor_curve_card(&mut self, ui: &mut Ui, pal: Palette, input: &crate::app::DisplayInput) {
        let profile = self.state.active_profile().clone();
        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Monitor shaping preview",
                "How the in-app steering readout reacts to raw wheel travel.",
                |ui| {
                    widgets::pill(
                        ui,
                        "Display only",
                        pal.accent_2,
                        theme::alpha(pal.accent, 24),
                    );
                },
            );
            ui.add_space(10.0);
            draw_shaping_curve(ui, pal, &profile, input);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                widgets::pill(
                    ui,
                    &format!("Deadzone {}%", profile.deadzone),
                    theme::TEXT_2,
                    theme::PANEL_3,
                );
                widgets::pill(
                    ui,
                    &format!("Sensitivity {}%", profile.sensitivity),
                    theme::TEXT_2,
                    theme::PANEL_3,
                );
            });
            ui.add_space(6.0);
            hint_text(
                ui,
                "The dotted line is the unshaped axis. Games still receive the raw wheel axis; this curve only affects visuals here.",
            );
        });
    }
}

fn hat_label(hat: i8) -> &'static str {
    match hat {
        0 => "Up",
        1 => "Up-right",
        2 => "Right",
        3 => "Down-right",
        4 => "Down",
        5 => "Down-left",
        6 => "Left",
        7 => "Up-left",
        _ => "Centered",
    }
}

/// Draw the response curve for the in-app steering shaping. The x axis is
/// raw travel from full left to full right; y is the shaped readout.
fn draw_shaping_curve(ui: &mut Ui, pal: Palette, profile: &Profile, input: &crate::app::DisplayInput) {
    let width = ui.available_width();
    let height = 164.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    let pad_l = 12.0;
    let pad_r = 12.0;
    let pad_t = 12.0;
    let pad_b = 24.0;
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + pad_l, rect.top() + pad_t),
        Pos2::new(rect.right() - pad_r, rect.bottom() - pad_b),
    );
    painter.rect_filled(plot, CornerRadius::same(10), theme::BG_SOFT);
    painter.rect_stroke(
        plot,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, theme::border()),
        StrokeKind::Inside,
    );

    // Grid.
    for i in 1..4 {
        let f = i as f32 / 4.0;
        let y = plot.bottom() - plot.height() * f;
        painter.line_segment(
            [Pos2::new(plot.left() + 1.0, y), Pos2::new(plot.right() - 1.0, y)],
            Stroke::new(1.0_f32, theme::alpha(theme::TEXT, 16)),
        );
    }
    for i in 1..4 {
        let f = i as f32 / 4.0;
        let x = plot.left() + plot.width() * f;
        painter.line_segment(
            [Pos2::new(x, plot.top() + 1.0), Pos2::new(x, plot.bottom() - 1.0)],
            Stroke::new(1.0_f32, theme::alpha(theme::TEXT, if i == 2 { 30 } else { 14 })),
        );
    }

    let to_screen = |raw: f32, shaped: f32| -> Pos2 {
        let x = plot.left() + (raw * 0.5 + 0.5) * plot.width();
        let y = plot.bottom() - (shaped * 0.5 + 0.5) * plot.height();
        Pos2::new(x, y)
    };

    // Reference (unshaped) line, dotted.
    let mut ref_pts = Vec::new();
    for i in 0..=34 {
        let raw = -1.0 + 2.0 * i as f32 / 34.0;
        ref_pts.push(to_screen(raw, raw));
    }
    let dotted = Shape::dashed_line(&ref_pts, Stroke::new(1.0_f32, theme::alpha(theme::MUTED, 110)), 4.0, 4.0);
    painter.extend(dotted);

    // Shaped curve.
    let samples = 120usize;
    let mut curve = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let raw = -1.0 + 2.0 * i as f32 / samples as f32;
        let shaped = model::shape_input(raw, profile.deadzone, profile.sensitivity);
        curve.push(to_screen(raw, shaped));
    }
    painter.add(Shape::line(
        curve.clone(),
        Stroke::new(6.0_f32, theme::alpha(pal.accent, 30)),
    ));
    painter.add(Shape::line(curve, Stroke::new(2.4_f32, pal.accent)));

    // Live marker (right half shows the shaped readout for the current input).
    if input.has_signal() {
        let raw = input.wheel_raw.clamp(-1.0, 1.0);
        let point = to_screen(raw, input.wheel);
        painter.circle_filled(point, 9.0, theme::alpha(pal.accent, 40));
        painter.circle_filled(point, 4.4, Color32::from_rgb(245, 250, 255));
        painter.circle_stroke(point, 4.4, Stroke::new(2.0_f32, pal.accent));
    }

    // Labels.
    let label_color = theme::MUTED_2;
    painter.text(
        Pos2::new(plot.left(), rect.bottom() - 4.0),
        Align2::LEFT_BOTTOM,
        "Raw axis",
        theme::medium(10.0),
        label_color,
    );
    painter.text(
        Pos2::new(plot.right(), rect.bottom() - 4.0),
        Align2::RIGHT_BOTTOM,
        "Shaped readout \u{2191}",
        theme::medium(10.0),
        label_color,
    );
    painter.text(
        Pos2::new(plot.left() + 6.0, plot.top() + 5.0),
        Align2::LEFT_TOP,
        "R",
        theme::semibold(9.5),
        label_color,
    );
    painter.text(
        Pos2::new(plot.right() - 6.0, plot.bottom() - 5.0),
        Align2::RIGHT_BOTTOM,
        "L",
        theme::semibold(9.5),
        label_color,
    );
}

/// Force feedback test dialog.
impl HubApp {
    pub fn test_modal(&mut self, ctx: &egui::Context, pal: Palette) {
        if !self.test_open {
            return;
        }
        let demo = self.state.options.demo_input;
        let connected = self.snapshot.connection.is_connected();
        let running = self.test_running();
        let mut strength = self.test_strength;
        let mut duration_ms = self.test_duration_ms;
        let mut start_kind: Option<TestKind> = None;
        let mut stop = false;
        let mut close = false;

        let modal = egui::Modal::new(Id::new("hub_test_modal"))
            .frame(modal_frame())
            .backdrop_color(Color32::from_black_alpha(160));

        let response = modal.show(ctx, |ui| {
            ui.set_width(470.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Test the wheel")
                            .font(theme::bold(23.0))
                            .color(theme::TEXT),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if widgets::icon_button(ui, Icon::Close, 30.0, theme::TEXT_2, "Close dialog", true)
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.add_space(12.0);

            if demo {
                widgets::notice(
                    ui,
                    Icon::Info,
                    "Simulated input is on. Tests animate the on-screen wheel and send nothing to hardware.",
                    theme::TEXT_2,
                    theme::WARNING,
                );
            } else if connected {
                widgets::notice(
                    ui,
                    Icon::Shield,
                    "Low-strength forces (capped at 60%) are sent to the wheel and stop automatically. Keep hands and cables clear of the rim while testing.",
                    theme::TEXT_2,
                    pal.accent,
                );
            } else {
                widgets::notice(
                    ui,
                    Icon::Info,
                    "No wheel is connected. Connect a wheel from the sidebar, or enable Simulated input in Settings to preview tests.",
                    theme::TEXT_2,
                    theme::DANGER,
                );
            }
            ui.add_space(14.0);

            widgets::slider_u8(
                ui,
                "Test strength (max 60%)",
                &mut strength,
                5..=60,
                1,
                pal.accent,
                ValueKind::Percent,
                &[],
                true,
            );
            widgets::slider_u16(
                ui,
                "Duration",
                &mut duration_ms,
                300..=3000,
                100,
                pal.accent,
                ValueKind::Millis,
                &[],
                true,
            );
            ui.add_space(8.0);

            let enabled = demo || connected;
            let mut clicked: Option<TestKind> = None;
            let kinds = [
                (TestKind::PullLeft, Icon::Rotate, "Pull left"),
                (TestKind::PullRight, Icon::Rotate, "Pull right"),
                (TestKind::Sine, Icon::Bolt, "Sine rumble"),
                (TestKind::SpringPulse, Icon::Refresh, "Spring pulse"),
            ];
            ui.columns(2, |cols| {
                for (index, (kind, icon, label)) in kinds.iter().enumerate() {
                    let col = &mut cols[index % 2];
                    let is_running = running == Some(*kind);
                    let width = col.available_width();
                    if widgets::icon_text_button(
                        col,
                        *icon,
                        label,
                        pal.accent,
                        is_running,
                        enabled,
                        width,
                    )
                    .clicked()
                    {
                        clicked = Some(*kind);
                    }
                    col.add_space(4.0);
                }
            });
            if let Some(kind) = clicked {
                start_kind = Some(kind);
            }

            ui.add_space(6.0);
            if let Some(kind) = running {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
                let frame = egui::Frame::new()
                    .fill(theme::alpha(pal.accent, 20))
                    .stroke(Stroke::new(1.0_f32, theme::alpha(pal.accent, 70)))
                    .corner_radius(CornerRadius::same(11));
                let inner = frame.show(ui, |ui| {
                    let _ = rect;
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let pulse = if self.state.options.reduce_motion {
                            1.0
                        } else {
                            0.55 + 0.45 * (self.anim_time() * 6.0).sin().abs()
                        };
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(
                            dot_rect.center(),
                            4.0,
                            theme::alpha(pal.accent, (110.0 + 145.0 * pulse) as u8),
                        );
                        ui.label(
                            RichText::new(format!("Running {} at {strength}%", kind.label()))
                                .font(theme::semibold(12.5))
                                .color(theme::TEXT),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::icon_text_button(
                                ui,
                                Icon::Stop,
                                "Stop test",
                                theme::DANGER,
                                false,
                                true,
                                112.0,
                            )
                            .clicked()
                            {
                                stop = true;
                            }
                        });
                    });
                });
                let _ = inner;
            } else {
                hint_text(
                    ui,
                    "Each test starts immediately and stops on its own after the chosen duration. Use Stop test to end it early.",
                );
            }

            ui.add_space(14.0);
            widgets::divider(ui);
            ui.horizontal(|ui| {
                hint_text(
                    ui,
                    "Keep your hands clear of the rim during a test.",
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_text_button(
                        ui,
                        Icon::Check,
                        "Done",
                        pal.accent,
                        true,
                        true,
                        96.0,
                    )
                    .clicked()
                    {
                        close = true;
                    }
                });
            });
        });

        if response.should_close() {
            close = true;
        }
        self.test_strength = strength.clamp(5, 60);
        self.test_duration_ms = duration_ms.clamp(300, 3000);
        if let Some(kind) = start_kind {
            self.start_test(kind);
        }
        if stop {
            self.stop_test();
        }
        if close {
            self.test_open = false;
        }
    }
}
