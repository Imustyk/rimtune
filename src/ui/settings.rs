//! Settings page: appearance, preferences, honest device details,
//! configuration backup and license information.

use super::widgets;
use super::{card_head, hint_text, split_widths};
use crate::app::{ConfirmAction, ConfirmDialog, HubApp};
use crate::hardware::Connection;
use crate::model::{self, ACCENTS, LICENSE_URL, REPO_URL};
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, CornerRadius, Layout, Margin, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

impl HubApp {
    pub fn settings_ui(&mut self, ui: &mut Ui, pal: Palette) {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Settings")
                    .font(theme::bold(28.0))
                    .color(theme::TEXT),
            );
            ui.add_space(1.0);
            ui.label(
                RichText::new(
                    "Personalize the control center, manage the input source and back up your configuration.",
                )
                .font(theme::regular(13.5))
                .color(theme::MUTED),
            );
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
                    self.appearance_card(ui, pal);
                    ui.add_space(gap);
                    self.preferences_card(ui, pal);
                },
            );

            ui.allocate_ui_with_layout(
                Vec2::new(right_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(right_w);
                    self.device_card(ui, pal);
                    ui.add_space(gap);
                    self.configuration_card(ui, pal);
                },
            );
        });

        ui.add_space(gap);
        about_card(ui, pal);
    }

    fn appearance_card(&mut self, ui: &mut Ui, pal: Palette) {
        let mut picked: Option<&'static str> = None;
        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Appearance",
                "Personalize highlights across the control center.",
                |_ui| {},
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for key in ACCENTS {
                    let selected = self.state.appearance.accent == key;
                    if accent_swatch(ui, key, selected).clicked() {
                        picked = Some(key);
                    }
                }
            });
            ui.add_space(12.0);

            let preview = picked
                .map(theme::palette)
                .unwrap_or_else(|| theme::palette(&self.state.appearance.accent));
            accent_preview(ui, preview);
            ui.add_space(8.0);
            hint_text(ui, "Applies instantly and is saved automatically.");
        });
        if let Some(key) = picked {
            if self.state.appearance.accent != key {
                self.state.appearance.accent = key.to_string();
                self.mark_edited();
            }
        }
        let _ = pal;
    }

    fn preferences_card(&mut self, ui: &mut Ui, pal: Palette) {
        let mut demo = self.state.options.demo_input;
        let mut hold_feel = self.state.options.hold_feel;
        let mut reduce_motion = self.state.options.reduce_motion;
        let mut auto_connect = self.state.options.auto_connect;
        let mut notifications = self.state.options.notifications;
        let mut close_to_tray = self.state.options.close_to_tray;

        let (orig_demo, orig_hold, orig_reduce, orig_auto, orig_notify) = (
            demo,
            hold_feel,
            reduce_motion,
            auto_connect,
            notifications,
        );

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Preferences",
                "Input source, wheel feel, motion and notification options.",
                |_ui| {},
            );
            ui.add_space(8.0);

            if widgets::toggle_row(
                ui,
                "Simulated input",
                "Generate wheel and pedal data in the app and turn force tests into animations. Off uses the real wheel.",
                &mut demo,
                pal.accent,
            ) {
                // handled after the card so notifications and state stay consistent
            }
            ui.add_space(4.0);
            widgets::divider(ui);

            widgets::toggle_row(
                ui,
                "Hold spring & damper on the wheel",
                "Keep app-generated spring and damper forces active on the wheel. Off saves the values without applying them.",
                &mut hold_feel,
                pal.accent,
            );
            ui.add_space(4.0);
            widgets::divider(ui);

            widgets::toggle_row(
                ui,
                "Reduce motion",
                "Shorten transitions, calm glows and keep the simulated wheel still unless you drag it.",
                &mut reduce_motion,
                pal.accent,
            );
            ui.add_space(4.0);
            widgets::divider(ui);

            widgets::toggle_row(
                ui,
                "Auto-connect on launch",
                "Look for a wheel when the app starts. Applies on next launch.",
                &mut auto_connect,
                pal.accent,
            );
            ui.add_space(4.0);
            widgets::divider(ui);

            widgets::toggle_row(
                ui,
                "Keep running in the tray when closed",
                "The wheel keeps its profile. To exit, right-click the tray icon and choose Quit.",
                &mut close_to_tray,
                pal.accent,
            );
            ui.add_space(4.0);
            widgets::divider(ui);

            widgets::toggle_row(
                ui,
                "In-app notifications",
                "Show toast confirmations for actions and hardware events.",
                &mut notifications,
                pal.accent,
            );
        });

        if close_to_tray != self.state.options.close_to_tray {
            self.state.options.close_to_tray = close_to_tray;
            self.mark_edited();
        }
        // Commit option changes with the side effects each option needs.
        if demo != orig_demo {
            self.state.options.demo_input = demo;
            if demo {
                // Entering simulated mode: stop any hardware/simulated test,
                // clear drag overrides and release any held forces on the wheel.
                self.hardware.stop_test();
                self.active_test = None;
                self.test_queue.clear();
                self.sim_test = None;
                self.demo_drag = None;
                self.demo_drag_until = None;
                self.notify("Simulated input enabled \u{2014} preview data only");
            } else {
                self.sim_test = None;
                self.demo_drag = None;
                self.demo_drag_until = None;
                self.notify("Simulated input disabled \u{2014} using the real wheel");
            }
            self.mark_edited();
        }
        if hold_feel != orig_hold {
            self.state.options.hold_feel = hold_feel;
            self.mark_edited();
            if hold_feel {
                self.notify("Wheel feel layer enabled \u{2014} spring & damper stay active on the wheel");
            } else {
                self.notify("Wheel feel layer disabled");
            }
        }
        if reduce_motion != orig_reduce {
            self.state.options.reduce_motion = reduce_motion;
            self.mark_edited();
        }
        if auto_connect != orig_auto {
            self.state.options.auto_connect = auto_connect;
            self.mark_edited();
            self.notify(if auto_connect {
                "Auto-connect will scan for the wheel on next launch"
            } else {
                "Auto-connect on launch disabled"
            });
        }
        if notifications != orig_notify {
            self.state.options.notifications = notifications;
            self.mark_edited();
            if notifications {
                self.notify("In-app notifications enabled");
            }
        }
    }

    fn device_card(&mut self, ui: &mut Ui, pal: Palette) {
        let connection = self.snapshot.connection.clone();
        let mut connect_clicked = false;
        let mut disconnect_clicked = false;
        let mut copy_payload: Option<String> = None;

        let summary = device_summary(&connection);
        let (badge_text, badge_fg, badge_bg, badge_dot, subtitle) = match &connection {
            Connection::Connected { info, .. } => (
                "Online",
                theme::SUCCESS,
                theme::alpha(theme::SUCCESS, 22),
                theme::SUCCESS,
                format!("{} \u{00b7} HID device details", info.name),
            ),
            Connection::Searching { detail } => (
                "Searching",
                theme::WARNING,
                theme::alpha(theme::WARNING, 22),
                theme::WARNING,
                detail.clone(),
            ),
            Connection::Error { message } => (
                "HID error",
                theme::DANGER,
                theme::alpha(theme::DANGER, 22),
                theme::DANGER,
                message.clone(),
            ),
            Connection::Idle => (
                "Offline",
                theme::MUTED,
                theme::PANEL_3,
                theme::MUTED_2,
                "No wheel connected".to_string(),
            ),
        };

        widgets::card(ui, |ui| {
            card_head(ui, "Device & firmware", &subtitle, |ui| {
                widgets::pill_with_dot(ui, badge_text, badge_fg, badge_bg, badge_dot);
            });
            ui.add_space(10.0);

            match &connection {
                Connection::Connected { info, .. } => {
                    widgets::status_row(ui, "Model", &info.name, Some(theme::SUCCESS));
                    widgets::status_row(
                        ui,
                        "Manufacturer",
                        info.manufacturer.as_deref().unwrap_or("Not reported"),
                        None,
                    );
                    widgets::status_row(
                        ui,
                        "USB product",
                        info.product.as_deref().unwrap_or("Not reported"),
                        None,
                    );
                    widgets::status_row(
                        ui,
                        "USB ID",
                        &format!(
                            "VID {:04x} \u{00b7} PID {:04x}",
                            info.vendor_id, info.product_id
                        ),
                        None,
                    );
                    widgets::status_row(ui, "Interface mode", &info.mode, None);
                    widgets::status_row(
                        ui,
                        "Report size",
                        &format!(
                            "{} byte output \u{00b7} {} byte input",
                            info.payload_len,
                            crate::hardware::INPUT_REPORT_LEN
                        ),
                        None,
                    );
                    widgets::status_row(
                        ui,
                        "Device release",
                        &format!("{} (bcdDevice 0x{:04x})", info.revision(), info.release_number),
                        None,
                    );
                    widgets::status_row(
                        ui,
                        "Serial number",
                        info.serial.as_deref().unwrap_or("Not reported"),
                        None,
                    );
                    let path_short = truncate_path(&info.path, 36);
                    status_row_tip(ui, "HID interface", &path_short, &info.path);
                    widgets::status_row(ui, "Firmware", "Not queried", None);
                    widgets::status_row(
                        ui,
                        "Input reports",
                        &format!("{} received", self.snapshot.input.report_count),
                        None,
                    );
                }
                Connection::Searching { .. } => {
                    widgets::status_row(ui, "Model", "Not detected yet", None);
                    widgets::status_row(ui, "USB ID", "\u{2014}", None);
                    widgets::status_row(ui, "Firmware", "Not queried", None);
                }
                Connection::Error { message } => {
                    widgets::status_row(ui, "Model", "Not available", None);
                    widgets::status_row(ui, "Error", message, Some(theme::DANGER));
                    widgets::status_row(ui, "Firmware", "Not queried", None);
                }
                Connection::Idle => {
                    widgets::status_row(ui, "Model", "Not connected", None);
                    widgets::status_row(ui, "USB ID", "\u{2014}", None);
                    widgets::status_row(ui, "Firmware", "Not queried", None);
                }
            }

            ui.add_space(8.0);
            hint_text(
                ui,
                "Firmware version and motor temperature are not exposed over this HID interface, so they are not shown as if they were read. Use Thrustmaster's official tools for firmware updates.",
            );
            ui.add_space(12.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                let connected = connection.is_connected();
                let searching = matches!(connection, Connection::Searching { .. });
                if connected || searching {
                    if widgets::secondary_button(ui, "Disconnect", true).clicked() {
                        disconnect_clicked = true;
                    }
                    if widgets::secondary_button(ui, "Reconnect", true).clicked() {
                        disconnect_clicked = true;
                        connect_clicked = true;
                    }
                } else if widgets::primary_button(ui, "Connect", pal.accent, true).clicked() {
                    connect_clicked = true;
                }
                if widgets::secondary_button(ui, "Copy device info", true).clicked() {
                    copy_payload = Some(summary);
                }
            });
        });

        if disconnect_clicked {
            self.disconnect_wheel();
        }
        if connect_clicked {
            self.connect_wheel();
        }
        if let Some(text) = copy_payload {
            ui.ctx().copy_text(text);
            self.notify("Device info copied to clipboard");
        }
    }

    fn configuration_card(&mut self, ui: &mut Ui, pal: Palette) {
        let mut export = false;
        let mut import = false;
        let mut reset = false;
        let config_path = model::config_path();

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Configuration",
                "Back up your profiles or restore factory defaults.",
                |_ui| {},
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if widgets::secondary_button(ui, "Export configuration", true).clicked() {
                    export = true;
                }
                if widgets::secondary_button(ui, "Import configuration", true).clicked() {
                    import = true;
                }
                if widgets::danger_button(ui, "Reset all settings", true).clicked() {
                    reset = true;
                }
            });

            ui.add_space(10.0);
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Exports include every profile, appearance choice and preference. Import accepts a previously exported JSON file and replaces the current configuration.",
                    )
                    .font(theme::regular(11.5))
                    .color(theme::MUTED),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("Saved automatically to:")
                    .font(theme::medium(11.0))
                    .color(theme::MUTED_2),
            );
            ui.add_space(-2.0);
            ui.add(
                egui::Label::new(
                    RichText::new(config_path.display().to_string())
                        .font(egui::FontId::monospace(11.0))
                        .color(theme::TEXT_2),
                )
                .wrap(),
            );
        });

        if export {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("RimTune backup", &["json"])
                .set_file_name("rimtune-backup.json")
                .save_file()
            {
                match self.state.export_json() {
                    Ok(json) => match std::fs::write(&path, json) {
                        Ok(()) => self.notify(format!("Configuration exported to {}", path.display())),
                        Err(error) => self.notify_error(format!("Could not write backup: {error}")),
                    },
                    Err(error) => self.notify_error(format!("Could not export configuration: {error}")),
                }
            }
        }
        if import {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("RimTune backup", &["json"])
                .pick_file()
            {
                match std::fs::read_to_string(&path) {
                    Ok(raw) => self.import_backup(&raw),
                    Err(error) => self.notify_error(format!("Could not read backup: {error}")),
                }
            }
        }
        if reset {
            self.confirm = Some(ConfirmDialog {
                title: "Reset all settings?".to_string(),
                body: "Every profile, preference and appearance choice will be restored to factory defaults, including the built-in Default profile. Your saved configuration file will be overwritten. This cannot be undone.".to_string(),
                confirm_label: "Reset everything".to_string(),
                danger: true,
                action: ConfirmAction::ResetAll,
            });
        }
        let _ = pal;
    }
}

// ---------------------------------------------------------------------------
// Appearance widgets
// ---------------------------------------------------------------------------

fn accent_swatch(ui: &mut Ui, key: &str, selected: bool) -> egui::Response {
    let pal = theme::palette(key);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(96.0, 38.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let bg = if selected {
        theme::alpha(pal.accent, 30)
    } else if hovered {
        theme::PANEL_3
    } else {
        theme::PANEL_2
    };
    let stroke = if selected {
        pal.accent
    } else if hovered {
        theme::border_strong()
    } else {
        theme::border()
    };
    painter.rect_filled(rect, CornerRadius::same(11), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0_f32, stroke),
        StrokeKind::Inside,
    );
    let cy = rect.center().y;
    painter.circle_filled(egui::Pos2::new(rect.left() + 19.0, cy), 6.5, pal.accent);
    if selected {
        painter.circle_stroke(
            egui::Pos2::new(rect.left() + 19.0, cy),
            9.5,
            Stroke::new(1.5_f32, theme::alpha(pal.accent, 160)),
        );
    }
    painter.text(
        egui::Pos2::new(rect.left() + 34.0, cy),
        egui::Align2::LEFT_CENTER,
        pal.label,
        theme::semibold(12.0),
        if selected { theme::TEXT } else { theme::TEXT_2 },
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{} accent", pal.label))
}

fn accent_preview(ui: &mut Ui, pal: Palette) {
    egui::Frame::new()
        .fill(theme::BG_SOFT)
        .stroke(Stroke::new(1.0_f32, theme::border()))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::new(124.0, 24.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, CornerRadius::same(99), theme::alpha(pal.accent, 26));
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(99),
                    Stroke::new(1.0_f32, theme::alpha(pal.accent, 80)),
                    StrokeKind::Inside,
                );
                let dot = egui::Pos2::new(rect.left() + 14.0, rect.center().y);
                painter.circle_filled(dot, 3.6, pal.accent);
                painter.text(
                    egui::Pos2::new(rect.left() + 24.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Accent preview",
                    theme::semibold(11.5),
                    theme::TEXT,
                );

                let bar_w = (ui.available_width() - 4.0).clamp(60.0, 230.0);
                let (bar, _) = ui.allocate_exact_size(Vec2::new(bar_w, 24.0), Sense::hover());
                let painter = ui.painter();
                let track = egui::Rect::from_center_size(
                    bar.center(),
                    Vec2::new(bar.width(), 8.0),
                );
                painter.rect_filled(track, CornerRadius::same(4), theme::PANEL_3);
                let fill = egui::Rect::from_min_size(
                    track.min,
                    Vec2::new(track.width() * 0.64, track.height()),
                );
                painter.rect_filled(fill, CornerRadius::same(4), pal.accent);
                let knob = egui::Pos2::new(fill.right(), bar.center().y);
                painter.circle_filled(knob, 7.0, theme::BG_SOFT);
                painter.circle_filled(knob, 5.2, pal.accent_2);
            });
        });
}

// ---------------------------------------------------------------------------
// Device helpers
// ---------------------------------------------------------------------------

fn device_summary(connection: &Connection) -> String {
    let mut out = String::new();
    out.push_str("RimTune device info\n");
    match connection {
        Connection::Connected { info, .. } => {
            out.push_str(&format!("Model: {}\n", info.name));
            out.push_str(&format!(
                "Manufacturer: {}\n",
                info.manufacturer.as_deref().unwrap_or("Not reported")
            ));
            out.push_str(&format!(
                "USB product: {}\n",
                info.product.as_deref().unwrap_or("Not reported")
            ));
            out.push_str(&format!(
                "USB ID: VID {:04x} PID {:04x}\n",
                info.vendor_id, info.product_id
            ));
            out.push_str(&format!("Interface mode: {}\n", info.mode));
            out.push_str(&format!(
                "Report size: {} byte output, {} byte input\n",
                info.payload_len,
                crate::hardware::INPUT_REPORT_LEN
            ));
            out.push_str(&format!(
                "Device release: {} (bcdDevice 0x{:04x})\n",
                info.revision(),
                info.release_number
            ));
            out.push_str(&format!(
                "Serial: {}\n",
                info.serial.as_deref().unwrap_or("Not reported")
            ));
            out.push_str(&format!("HID interface: {}\n", info.path));
            out.push_str("Firmware: Not queried (not exposed over HID)\n");
        }
        Connection::Searching { detail } => {
            out.push_str(&format!("Status: Searching ({detail})\n"));
        }
        Connection::Error { message } => {
            out.push_str(&format!("Status: HID error ({message})\n"));
        }
        Connection::Idle => out.push_str("Status: Not connected\n"),
    }
    out
}

fn truncate_path(path: &str, max_chars: usize) -> String {
    let count = path.chars().count();
    if count <= max_chars {
        return path.to_string();
    }
    let tail: String = path
        .chars()
        .skip(count.saturating_sub(max_chars.saturating_sub(1)))
        .collect();
    format!("\u{2026}{tail}")
}

fn status_row_tip(ui: &mut Ui, label: &str, value: &str, tip: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::regular(13.0))
                .color(theme::MUTED),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(egui::FontId::monospace(11.0))
                    .color(theme::TEXT_2),
            )
            .on_hover_text(tip);
        });
    });
}

// ---------------------------------------------------------------------------
// About & license
// ---------------------------------------------------------------------------

fn about_card(ui: &mut Ui, pal: Palette) {
    widgets::card(ui, |ui| {
        card_head(
            ui,
            "About & license",
            &format!(
                "RimTune v{APP_VERSION} \u{00b7} native Windows app for Thrustmaster racing wheels"
            ),
            |ui| {
                widgets::pill(
                    ui,
                    "GPL-3.0-or-later",
                    pal.accent_2,
                    theme::alpha(pal.accent, 24),
                );
            },
        );
        ui.add_space(10.0);

        ui.add(
            egui::Label::new(
                RichText::new(
                    "RimTune is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.",
                )
                .font(theme::regular(12.5))
                .color(theme::TEXT_2),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 6.0);
            ui.hyperlink_to(
                RichText::new("Source code on GitHub")
                    .font(theme::semibold(12.5))
                    .color(pal.accent_2),
                REPO_URL,
            );
            ui.hyperlink_to(
                RichText::new("GNU GPL v3 license text")
                    .font(theme::semibold(12.5))
                    .color(pal.accent_2),
                LICENSE_URL,
            );
        });

        ui.add_space(8.0);
        widgets::divider(ui);

        ui.add(
            egui::Label::new(
                RichText::new(
                    "Hardware control is implemented from the wheel-family USB protocol documented by the GPL-licensed hid-tmff2 driver. Firmware version and motor temperature are not queried over this interface. Force feedback tests are capped at 60% and stop automatically.",
                )
                .font(theme::regular(11.5))
                .color(theme::MUTED),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Bundled font: Inter, licensed under the SIL Open Font License 1.1. The license text is in assets/fonts.",
                )
                .font(theme::regular(11.5))
                .color(theme::MUTED),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "RimTune is an independent community project. It is not affiliated with, endorsed by, or sponsored by Thrustmaster or Guillemot Corporation. Thrustmaster and its product names are trademarks of their respective owners.",
                )
                .font(theme::regular(11.5))
                .color(theme::MUTED),
            )
            .wrap(),
        );
    });
}
