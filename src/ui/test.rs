//! Test page: one button per force effect, plus a check of every input.

use super::overview::steer_meter;
use super::widgets::{self, ValueKind};
use super::{card_head, hint_text, split_widths};
use crate::app::{DisplayInput, HubApp, SeenInput};
use crate::hardware::TestKind;
use crate::icons::{self, Icon};
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

impl HubApp {
    pub fn test_ui(&mut self, ui: &mut Ui, pal: Palette) {
        let mut copy = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 160.0).max(200.0));
                ui.label(RichText::new("Test").font(theme::bold(28.0)).color(theme::TEXT));
                ui.label(
                    RichText::new("Try every force, button and pedal, and record what works.")
                        .font(theme::regular(13.5))
                        .color(theme::MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                copy = widgets::secondary_button(ui, "Copy results", true).clicked();
            });
        });
        ui.add_space(14.0);

        self.force_test_card(ui, pal);
        ui.add_space(16.0);
        let (left, right) = split_widths(ui, 16.0, 0.62);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.allocate_ui_with_layout(Vec2::new(left, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(left);
                self.input_test_card(ui, pal);
            });
            ui.allocate_ui_with_layout(Vec2::new(right, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(right);
                temperature_card(ui);
            });
        });

        if copy {
            ui.ctx().copy_text(self.test_report());
            self.notify("Test results copied");
        }
    }

    fn force_test_card(&mut self, ui: &mut Ui, pal: Palette) {
        let demo = self.state.options.demo_input;
        let enabled = self.can_test();
        let running = self.test_running();
        let busy = running.is_some() || !self.test_queue.is_empty();
        let mut start = None;
        let mut run_all = false;
        let mut stop = false;

        widgets::card(ui, |ui| {
            let subtitle = if demo {
                "Simulated input is on: tests only move the wheel on screen."
            } else if enabled {
                "Hold the rim lightly and keep fingers clear of the spokes. Every test stops by itself."
            } else {
                "Connect a wheel to run these tests."
            };
            card_head(ui, "Force feedback", subtitle, |ui| {
                if busy {
                    stop = widgets::danger_button(ui, "Stop", true).clicked();
                } else {
                    run_all =
                        widgets::primary_button(ui, "Run all tests", pal.accent, enabled).clicked();
                }
            });
            ui.add_space(12.0);

            ui.columns(2, |cols| {
                widgets::slider_u8(
                    &mut cols[0],
                    "Strength (max 60%)",
                    &mut self.test_strength,
                    5..=60,
                    1,
                    pal.accent,
                    ValueKind::Percent,
                    &[],
                    !busy,
                );
                widgets::slider_u16(
                    &mut cols[1],
                    "Duration",
                    &mut self.test_duration_ms,
                    300..=3000,
                    100,
                    pal.accent,
                    ValueKind::Millis,
                    &[],
                    !busy,
                );
            });
            ui.add_space(6.0);

            let gap = 10.0;
            let per_row = if ui.available_width() > 620.0 { 4 } else { 3 };
            let width = (ui.available_width() - gap * (per_row - 1) as f32) / per_row as f32;
            for row in TestKind::ALL.chunks(per_row) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for kind in row {
                        let result = self.test_results[index(*kind)];
                        let on = running == Some(*kind);
                        if test_tile(ui, *kind, width, result, on, enabled, pal.accent) {
                            start = Some(*kind);
                        }
                    }
                });
            }
            ui.add_space(4.0);
            self.feedback_row(ui, pal, running);
        });

        if stop {
            self.stop_test();
        }
        if run_all {
            self.test_results = [None; 12];
            self.last_test = None;
            self.test_queue = TestKind::ALL.into_iter().collect();
        }
        if let Some(kind) = start {
            self.test_queue.clear();
            self.start_test(kind);
        }
    }

    /// Ask what the last test felt like. Windows accepting a command does not
    /// prove that the motor moved, so only the user can answer this.
    fn feedback_row(&mut self, ui: &mut Ui, pal: Palette, running: Option<TestKind>) {
        let Some(kind) = running.or(self.last_test) else {
            hint_text(ui, "Choose a test. You can then record whether you felt it.");
            return;
        };
        let question = if self.test_queue.is_empty() {
            format!("Did you feel {}?", kind.label().to_lowercase())
        } else {
            format!("Did you feel {}? Answer for the next test.", kind.label().to_lowercase())
        };
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 38.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(question)
                        .font(theme::semibold(13.5))
                        .color(theme::TEXT),
                );
                let answer = &mut self.test_results[index(kind)];
                if widgets::icon_text_button(
                    ui,
                    Icon::Check,
                    "Yes",
                    theme::SUCCESS,
                    *answer == Some(true),
                    true,
                    84.0,
                )
                .clicked()
                {
                    *answer = Some(true);
                }
                if widgets::icon_text_button(
                    ui,
                    Icon::Close,
                    "No",
                    theme::DANGER,
                    *answer == Some(false),
                    true,
                    84.0,
                )
                .clicked()
                {
                    *answer = Some(false);
                }
                let done = self.test_results.iter().flatten().count();
                let good = self.test_results.iter().flatten().filter(|ok| **ok).count();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if done > 0 && widgets::ghost_button(ui, "Clear", pal.accent_2).clicked() {
                        self.test_results = [None; 12];
                    }
                    ui.label(
                        RichText::new(format!("{good} of 12 working, {done} answered"))
                            .font(theme::medium(12.5))
                            .color(theme::MUTED),
                    );
                });
            },
        );
    }

    fn input_test_card(&mut self, ui: &mut Ui, pal: Palette) {
        let input = self.display_input();
        let count = self.button_count();
        let range = self.effective_range() as f32 / 2.0;
        let signal = input.has_signal();
        let seen = self.seen;
        let mut reset = false;

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Buttons, pedals and steering",
                "Press and turn everything once. Controls that work turn green.",
                |ui| reset = widgets::secondary_button(ui, "Start over", true).clicked(),
            );
            ui.add_space(12.0);

            let found = (seen.buttons & ((1u64 << count) - 1) as u32).count_ones();
            line(ui, "Buttons", &format!("{found} of {count} seen"));
            widgets::button_lights(
                ui,
                if signal { input.buttons } else { 0 },
                seen.buttons,
                count,
                pal.accent,
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                dpad(ui, &input, &seen, pal.accent);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    let colors = [theme::SUCCESS, theme::DANGER, theme::WARNING];
                    let values = [input.gas, input.brake, input.clutch];
                    for (i, name) in ["Throttle", "Brake", "Clutch"].into_iter().enumerate() {
                        pedal_line(ui, name, values[i], seen.pedals[i], colors[i], signal);
                    }
                });
            });
            ui.add_space(10.0);

            let now = if signal {
                format!("{:+.0}\u{00b0}", input.wheel_raw * range)
            } else {
                "--".into()
            };
            line(ui, "Steering", &now);
            steer_meter(ui, if signal { input.wheel_raw } else { 0.0 }, pal.accent);
            hint_text(
                ui,
                &format!(
                    "Furthest so far: {:.0}\u{00b0} left, {:.0}\u{00b0} right, of {range:.0}\u{00b0} each way.",
                    seen.left * range,
                    seen.right * range
                ),
            );
        });
        if reset {
            self.seen = SeenInput::default();
        }
    }

    fn test_report(&self) -> String {
        let wheel = match self.snapshot.connection.details() {
            Some(info) => format!("{} ({}, {})", info.name, info.usb_id(), info.mode),
            None => "no wheel connected".into(),
        };
        let mut out = format!(
            "RimTune {} test results\nWheel: {wheel}\nSimulated input: {}\n",
            env!("CARGO_PKG_VERSION"),
            if self.state.options.demo_input { "yes" } else { "no" },
        );
        for kind in TestKind::ALL {
            let result = match self.test_results[index(kind)] {
                Some(true) => "felt",
                Some(false) => "NOT felt",
                None => "not answered",
            };
            out.push_str(&format!("{}: {result}\n", kind.label()));
        }
        let buttons: Vec<String> = (0..self.button_count())
            .filter(|i| self.seen.buttons & (1 << i) != 0)
            .map(|i| (i + 1).to_string())
            .collect();
        let [gas, brake, clutch] = self.seen.pedals.map(|v| (v * 100.0).round());
        out.push_str(&format!(
            "Buttons seen: {}\nPedal peaks: throttle {gas}%, brake {brake}%, clutch {clutch}%\n",
            if buttons.is_empty() { "none".into() } else { buttons.join(", ") },
        ));
        out
    }
}

fn index(kind: TestKind) -> usize {
    TestKind::ALL.iter().position(|k| *k == kind).unwrap_or(0)
}

fn test_tile(
    ui: &mut Ui,
    kind: TestKind,
    width: f32,
    result: Option<bool>,
    running: bool,
    enabled: bool,
    accent: Color32,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 58.0), sense);
    let hovered = enabled && response.hovered();
    let painter = ui.painter_at(rect);
    let fill = if running {
        theme::mix(theme::PANEL_2, accent, 0.28)
    } else if hovered {
        theme::PANEL_3
    } else {
        theme::PANEL_2
    };
    painter.rect_filled(rect, CornerRadius::same(10), fill);
    if running {
        painter.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.5_f32, accent),
            StrokeKind::Inside,
        );
    }
    let left = rect.left() + 14.0;
    painter.text(
        Pos2::new(left, rect.top() + 21.0),
        Align2::LEFT_CENTER,
        kind.label(),
        theme::semibold(13.5),
        if enabled { theme::TEXT } else { theme::MUTED_2 },
    );
    painter.text(
        Pos2::new(left, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        kind.expect(),
        theme::regular(12.0),
        if enabled { theme::MUTED } else { theme::MUTED_2 },
    );
    if let Some(ok) = result {
        let (icon, color) = if ok {
            (Icon::Check, theme::SUCCESS)
        } else {
            (Icon::Close, theme::DANGER)
        };
        let spot = Rect::from_center_size(
            Pos2::new(rect.right() - 17.0, rect.top() + 18.0),
            Vec2::splat(15.0),
        );
        icons::draw_icon(&painter, icon, spot, color);
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

fn line(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(theme::semibold(12.5)).color(theme::TEXT_2));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(theme::medium(12.5)).color(theme::MUTED));
        });
    });
}

/// Eight D-pad directions around a center, clockwise from up.
fn dpad(ui: &mut Ui, input: &DisplayInput, seen: &SeenInput, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(84.0), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 42.0, theme::PANEL_2);
    for i in 0..8u8 {
        let angle = (i as f32 * 45.0 - 90.0).to_radians();
        let at = rect.center() + Vec2::new(angle.cos(), angle.sin()) * 29.0;
        let color = if input.has_signal() && input.hat == i as i8 {
            accent
        } else if seen.hat & (1 << i) != 0 {
            theme::SUCCESS
        } else {
            theme::MUTED_2
        };
        painter.circle_filled(at, if i % 2 == 0 { 6.0 } else { 4.0 }, color);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "D-pad",
        theme::medium(10.5),
        theme::MUTED,
    );
}

fn pedal_line(ui: &mut Ui, name: &str, value: f32, peak: f32, color: Color32, signal: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
    let painter = ui.painter();
    let y = rect.center().y;
    painter.text(
        Pos2::new(rect.left(), y),
        Align2::LEFT_CENTER,
        name,
        theme::medium(12.5),
        theme::TEXT_2,
    );
    let track = Rect::from_min_max(
        Pos2::new(rect.left() + 66.0, y - 4.0),
        Pos2::new(rect.right() - 118.0, y + 4.0),
    );
    painter.rect_filled(track, CornerRadius::same(4), theme::PANEL_3);
    if signal {
        let mut fill = track;
        fill.set_width(track.width() * value.clamp(0.0, 1.0));
        painter.rect_filled(fill, CornerRadius::same(4), color);
    }
    // A pedal counts as working once it has reached nearly full travel.
    let (text, shade) = if peak >= 0.95 {
        ("Full travel".to_string(), theme::SUCCESS)
    } else if peak > 0.02 {
        (format!("Peak {:.0}%", peak * 100.0), theme::MUTED)
    } else {
        ("Not pressed yet".to_string(), theme::MUTED)
    };
    painter.text(
        Pos2::new(rect.right(), y),
        Align2::RIGHT_CENTER,
        text,
        theme::medium(12.0),
        shade,
    );
}

fn temperature_card(ui: &mut Ui) {
    widgets::card(ui, |ui| {
        card_head(ui, "Motor temperature", "", |_| {});
        ui.add_space(4.0);
        ui.label(
            RichText::new("Not available")
                .font(theme::display_bold(26.0))
                .color(theme::TEXT_2),
        );
        ui.add_space(2.0);
        for text in [
            "The T300 watches its own temperature, but no documented USB command reads it, so the app cannot show a number.",
            "Signs of a hot motor: the fan speeds up and forces get weaker until it cools. Run Pull left now and again after a long session. If it feels weaker, let the wheel rest.",
        ] {
            hint_text(ui, text);
            ui.add_space(4.0);
        }
    });
}
