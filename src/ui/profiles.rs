//! Profiles library: saved wheel setups plus the profile editor and
//! confirmation dialogs.

use super::widgets;
use super::{hint_text, modal_frame};
use crate::app::{ConfirmAction, HubApp};
use crate::icons::{self, Icon};
use crate::model::{Profile, PROFILE_COLORS, PROFILE_ICONS};
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Default)]
struct CardActions {
    apply: Option<String>,
    edit: Option<String>,
    duplicate: Option<String>,
    delete: Option<String>,
}

impl HubApp {
    pub fn profiles_ui(&mut self, ui: &mut Ui, pal: Palette) {
        let mut new_profile = false;
        let profiles = self.state.profiles.clone();
        let active_id = self.state.active_profile_id.clone();
        let total = profiles.len();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Driving profiles")
                        .font(theme::bold(28.0))
                        .color(theme::TEXT),
                );
                ui.add_space(1.0);
                ui.label(
                    RichText::new(format!(
                        "Save wheel setups for each game and switch between them instantly. {total} saved profile{}.",
                        if total == 1 { "" } else { "s" }
                    ))
                    .font(theme::regular(13.5))
                    .color(theme::MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_text_button(
                    ui,
                    Icon::Plus,
                    "New profile",
                    pal.accent,
                    true,
                    true,
                    148.0,
                )
                .clicked()
                {
                    new_profile = true;
                }
            });
        });
        ui.add_space(14.0);

        let mut actions = CardActions::default();
        let gap = 16.0;
        let cols = 2usize;
        let rows = (profiles.len() + cols - 1) / cols;
        for row in 0..rows {
            ui.columns(cols, |columns| {
                for col in 0..cols {
                    let index = row * cols + col;
                    let ui = &mut columns[col];
                    if let Some(profile) = profiles.get(index) {
                        let active = profile.id == active_id;
                        profile_card(ui, pal, profile, active, total, &mut actions);
                    }
                }
            });
            ui.add_space(gap);
        }

        if new_profile {
            self.open_new_profile();
        }
        if let Some(id) = actions.apply {
            self.select_profile(&id);
        }
        if let Some(id) = actions.edit {
            self.open_edit_profile(&id);
        }
        if let Some(id) = actions.duplicate {
            self.duplicate_profile(&id);
        }
        if let Some(id) = actions.delete {
            if let Some(profile) = self.state.profiles.iter().find(|p| p.id == id) {
                let name = profile.name.clone();
                self.confirm = Some(crate::app::ConfirmDialog {
                    title: "Delete profile?".to_string(),
                    body: format!(
                        "\u{201c}{name}\u{201d} will be removed from your library. This cannot be undone."
                    ),
                    confirm_label: "Delete profile".to_string(),
                    danger: true,
                    action: ConfirmAction::DeleteProfile { id },
                });
            }
        }
    }

    pub fn profile_editor_modal(&mut self, ctx: &egui::Context, pal: Palette) {
        let Some(mut editor) = self.profile_editor.take() else {
            return;
        };
        let mut close = false;
        let mut save = false;

        let modal = egui::Modal::new(Id::new("hub_profile_editor"))
            .frame(modal_frame())
            .backdrop_color(Color32::from_black_alpha(160));

        let response = modal.show(ctx, |ui| {
            ui.set_width(604.0);

            // Header.
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if editor.is_new {
                            "New profile"
                        } else {
                            "Edit profile"
                        })
                        .font(theme::bold(22.0))
                        .color(theme::TEXT),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if widgets::icon_button(
                        ui,
                        Icon::Close,
                        30.0,
                        theme::TEXT_2,
                        "Close dialog",
                        true,
                    )
                    .clicked()
                    {
                        close = true;
                    }
                });
            });
            ui.add_space(6.0);
            widgets::divider(ui);

            let locked = editor.profile.locked;

            ScrollArea::vertical()
                .id_salt("profile_editor_scroll")
                .max_height(432.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 7.0;

                    field_label(ui, "Profile name");
                    let name_resp = ui.add(
                        egui::TextEdit::singleline(&mut editor.profile.name)
                            .hint_text("e.g. Le Mans Ultimate")
                            .char_limit(32)
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(10, 8))
                            .font(theme::medium(13.5))
                            .text_color(if locked { theme::MUTED } else { theme::TEXT })
                            .interactive(!locked),
                    );
                    if locked {
                        hint_text(
                            ui,
                            "The built-in Default profile keeps its name and description. Its tuning can still be edited.",
                        );
                    } else if name_resp.changed() && editor.error.is_some() {
                        editor.error = None;
                    }

                    ui.add_space(2.0);
                    field_label(ui, "Description");
                    let desc_resp = ui.add(
                        egui::TextEdit::singleline(&mut editor.profile.description)
                            .hint_text("Short note about this setup")
                            .char_limit(80)
                            .desired_width(f32::INFINITY)
                            .margin(Margin::symmetric(10, 8))
                            .font(theme::regular(13.0))
                            .text_color(if locked { theme::MUTED } else { theme::TEXT })
                            .interactive(!locked),
                    );
                    if desc_resp.changed() && editor.error.is_some() {
                        editor.error = None;
                    }

                    ui.add_space(4.0);
                    field_label(ui, "Icon");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for key in PROFILE_ICONS {
                            let selected = editor.profile.icon == key;
                            if icon_tile(ui, key, selected, pal.accent, theme::TEXT_2).clicked()
                            {
                                editor.profile.icon = key.to_string();
                            }
                        }
                    });

                    ui.add_space(4.0);
                    field_label(ui, "Profile colour");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        for hex in PROFILE_COLORS {
                            let selected = editor.profile.color.eq_ignore_ascii_case(hex);
                            if color_swatch(ui, hex, selected, pal.accent).clicked() {
                                editor.profile.color = hex.to_string();
                            }
                        }
                        ui.add_space(4.0);
                        let color = theme::parse_hex_color(&editor.profile.color);
                        ui.label(
                            RichText::new(&editor.profile.color)
                                .font(theme::medium(11.5))
                                .color(theme::MUTED),
                        );
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 5.5, color);
                    });

                    widgets::divider(ui);

                    widgets::eyebrow(ui, "Wheel tuning", theme::MUTED);
                    ui.add_space(2.0);
                    ui.columns(2, |cols| {
                        let col = &mut cols[0];
                        widgets::slider_u16(
                            col,
                            "Rotation angle",
                            &mut editor.profile.angle,
                            270..=1080,
                            30,
                            pal.accent,
                            widgets::ValueKind::Degrees,
                            &[],
                            true,
                        );
                        let col = &mut cols[1];
                        widgets::slider_u8(
                            col,
                            "Force feedback strength",
                            &mut editor.profile.ffb,
                            0..=100,
                            1,
                            pal.accent,
                            widgets::ValueKind::Percent,
                            &[],
                            true,
                        );
                    });
                    ui.columns(2, |cols| {
                        let col = &mut cols[0];
                        widgets::slider_u8(
                            col,
                            "Damper",
                            &mut editor.profile.damper,
                            0..=100,
                            1,
                            pal.accent,
                            widgets::ValueKind::Percent,
                            &[],
                            true,
                        );
                        let col = &mut cols[1];
                        widgets::slider_u8(
                            col,
                            "Spring",
                            &mut editor.profile.spring,
                            0..=100,
                            1,
                            pal.accent,
                            widgets::ValueKind::Percent,
                            &[],
                            true,
                        );
                    });
                    widgets::toggle_row(
                        ui,
                        "Auto-center",
                        "Return the wheel toward center when released.",
                        &mut editor.profile.auto_center,
                        pal.accent,
                    );
                    widgets::slider_u8(
                        ui,
                        "Auto-center strength",
                        &mut editor.profile.centering,
                        0..=100,
                        1,
                        pal.accent,
                        widgets::ValueKind::Percent,
                        &[],
                        editor.profile.auto_center,
                    );

                    widgets::divider(ui);

                    widgets::eyebrow(ui, "Steering monitor shaping", theme::MUTED);
                    ui.add_space(2.0);
                    ui.columns(2, |cols| {
                        let col = &mut cols[0];
                        widgets::slider_u8(
                            col,
                            "Deadzone",
                            &mut editor.profile.deadzone,
                            0..=20,
                            1,
                            pal.accent,
                            widgets::ValueKind::Percent,
                            &[],
                            true,
                        );
                        let col = &mut cols[1];
                        widgets::slider_u8(
                            col,
                            "Sensitivity",
                            &mut editor.profile.sensitivity,
                            0..=100,
                            1,
                            pal.accent,
                            widgets::ValueKind::Percent,
                            &[50.0],
                            true,
                        );
                    });
                    widgets::notice(
                        ui,
                        Icon::Info,
                        "Deadzone and sensitivity affect only the in-app steering monitor. They are never sent to the wheel or applied to game input.",
                        theme::TEXT_2,
                        pal.accent,
                    );
                });

            ui.add_space(4.0);
            if let Some(error) = &editor.error {
                ui.add(
                    egui::Label::new(
                        RichText::new(error)
                            .font(theme::medium(12.0))
                            .color(theme::DANGER),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
            }
            widgets::divider(ui);
            ui.horizontal(|ui| {
                if editor.is_new {
                    hint_text(
                        ui,
                        "Saved profiles can be applied from the library or the top bar.",
                    );
                } else {
                    hint_text(ui, "Changes are saved to the library when you save.");
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if widgets::primary_button(ui, "Save profile", pal.accent, true).clicked() {
                        save = true;
                    }
                    if widgets::secondary_button(ui, "Cancel", true).clicked() {
                        close = true;
                    }
                });
            });
        });

        if save {
            if self.submit_profile_editor(&mut editor) {
                close = true;
            }
        }
        if response.should_close() {
            close = true;
        }
        if !close {
            self.profile_editor = Some(editor);
        }
    }

    pub fn confirm_modal(&mut self, ctx: &egui::Context, pal: Palette) {
        let Some(dialog) = self.confirm.take() else {
            return;
        };
        let mut confirmed = false;
        let mut cancelled = false;

        let modal = egui::Modal::new(Id::new("hub_confirm_modal"))
            .frame(modal_frame())
            .backdrop_color(Color32::from_black_alpha(160));

        let accent = if dialog.danger {
            theme::DANGER
        } else {
            pal.accent
        };
        let response = modal.show(ctx, |ui| {
            ui.set_width(430.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(
                    rect,
                    CornerRadius::same(12),
                    theme::alpha(accent, 24),
                );
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(12),
                    Stroke::new(1.0_f32, theme::alpha(accent, 80)),
                    StrokeKind::Inside,
                );
                icons::draw_icon(
                    painter,
                    if dialog.danger { Icon::Trash } else { Icon::Info },
                    Rect::from_center_size(rect.center(), Vec2::splat(21.0)),
                    accent,
                );
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(&dialog.title)
                            .font(theme::bold(20.0))
                            .color(theme::TEXT),
                    );
                });
            });
            ui.add_space(12.0);
            ui.add(
                egui::Label::new(
                    RichText::new(&dialog.body)
                        .font(theme::regular(13.5))
                        .color(theme::TEXT_2),
                )
                .wrap(),
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let danger = dialog.danger;
                    let clicked = if danger {
                        widgets::danger_button(ui, &dialog.confirm_label, true).clicked()
                    } else {
                        widgets::primary_button(ui, &dialog.confirm_label, pal.accent, true)
                            .clicked()
                    };
                    if clicked {
                        confirmed = true;
                    }
                    if widgets::secondary_button(ui, "Cancel", true).clicked() {
                        cancelled = true;
                    }
                });
            });
        });

        if response.should_close() {
            cancelled = true;
        }
        if confirmed {
            match dialog.action {
                ConfirmAction::DeleteProfile { id } => self.delete_profile(&id),
                ConfirmAction::ResetAll => self.reset_all(),
            }
        } else if !cancelled {
            self.confirm = Some(dialog);
        }
    }
}

// ---------------------------------------------------------------------------
// Cards and pickers
// ---------------------------------------------------------------------------

fn profile_card(
    ui: &mut Ui,
    pal: Palette,
    profile: &Profile,
    active: bool,
    total: usize,
    actions: &mut CardActions,
) {
    let color = theme::parse_hex_color(&profile.color);
    let can_delete = !profile.locked && total > 1;
    let fill = if active {
        theme::mix(theme::PANEL, color, 0.07)
    } else {
        theme::PANEL
    };
    let border = if active {
        theme::alpha(color, 150)
    } else {
        theme::border()
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Icon tile + badges.
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, CornerRadius::same(12), theme::alpha(color, 30));
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(12),
                    Stroke::new(1.0_f32, theme::alpha(color, 110)),
                    StrokeKind::Inside,
                );
                icons::draw_icon(
                    painter,
                    icons::profile_icon(&profile.icon),
                    Rect::from_center_size(rect.center(), Vec2::splat(22.0)),
                    color,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if profile.locked {
                        widgets::pill(ui, "Built-in", theme::TEXT_2, theme::PANEL_3);
                    }
                    if active {
                        widgets::pill_with_dot(ui, "Active", color, theme::alpha(color, 28), color);
                    }
                });
            });

            ui.add_space(10.0);
            ui.label(
                RichText::new(&profile.name)
                    .font(theme::bold(19.0))
                    .color(theme::TEXT),
            );
            ui.add_space(-2.0);
            ui.allocate_ui_with_layout(
                Vec2::new(ui.available_width(), 34.0),
                Layout::top_down(Align::Min),
                |ui| {
                    let description = if profile.description.is_empty() {
                        "No description provided."
                    } else {
                        profile.description.as_str()
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(description)
                                .font(theme::regular(12.5))
                                .color(theme::MUTED),
                        )
                        .wrap(),
                    );
                },
            );

            ui.add_space(8.0);
            ui.columns(4, |cols| {
                stat_block(&mut cols[0], "Rotation", &format!("{}\u{00b0}", profile.angle));
                stat_block(&mut cols[1], "FFB", &format!("{}\u{0025}", profile.ffb));
                stat_block(&mut cols[2], "Damper", &format!("{}\u{0025}", profile.damper));
                stat_block(&mut cols[3], "Spring", &format!("{}\u{0025}", profile.spring));
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Monitor shaping: sensitivity {}% \u{00b7} deadzone {}%",
                    profile.sensitivity, profile.deadzone
                ))
                .font(theme::regular(10.5))
                .color(theme::MUTED_2),
            );

            ui.add_space(2.0);
            widgets::divider(ui);

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                if active {
                    let resp = widgets::secondary_button(ui, "Active profile", false);
                    let _ = resp;
                } else if widgets::primary_button(ui, "Apply", pal.accent, true).clicked() {
                    actions.apply = Some(profile.id.clone());
                }
                if widgets::secondary_button(ui, "Edit", true).clicked() {
                    actions.edit = Some(profile.id.clone());
                }
                if widgets::secondary_button(ui, "Duplicate", true).clicked() {
                    actions.duplicate = Some(profile.id.clone());
                }
                let delete_resp = widgets::danger_button(ui, "Delete", can_delete);
                if delete_resp.clicked() {
                    actions.delete = Some(profile.id.clone());
                }
                if !can_delete {
                    delete_resp.on_disabled_hover_text(if profile.locked {
                        "The built-in Default profile cannot be deleted."
                    } else {
                        "At least one profile must remain."
                    });
                }
            });
        });
}

fn stat_block(ui: &mut Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::medium(11.5))
                .color(theme::MUTED),
        );
        ui.add_space(-3.0);
        ui.label(
            RichText::new(value)
                .font(theme::display_bold(17.0))
                .color(theme::TEXT),
        );
    });
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::semibold(11.5))
            .color(theme::TEXT_2),
    );
}

fn icon_tile(ui: &mut Ui, key: &str, selected: bool, accent: Color32, fg: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let bg = if selected {
        theme::alpha(accent, 34)
    } else if hovered {
        theme::PANEL_3
    } else {
        theme::PANEL_2
    };
    painter.rect_filled(rect, CornerRadius::same(11), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(
            1.0_f32,
            if selected {
                accent
            } else if hovered {
                theme::border_strong()
            } else {
                theme::border()
            },
        ),
        StrokeKind::Inside,
    );
    icons::draw_icon(
        painter,
        icons::profile_icon(key),
        Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
        if selected { accent } else { fg },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn color_swatch(
    ui: &mut Ui,
    hex: &str,
    selected: bool,
    accent: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let hovered = response.hovered();
    let color = theme::parse_hex_color(hex);
    let painter = ui.painter();
    let center = rect.center();
    if selected || hovered {
        painter.circle_stroke(
            center,
            14.5,
            Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, if selected { theme::TEXT } else { accent }),
        );
    }
    painter.circle_filled(center, 10.5, color);
    painter.circle_stroke(
        center,
        10.5,
        Stroke::new(1.0_f32, theme::alpha(Color32::BLACK, 90)),
    );
    if selected {
        let p = |x: f32, y: f32| -> Pos2 {
            Pos2::new(center.x + x * 0.72, center.y + y * 0.72)
        };
        painter.add(egui::Shape::line(
            vec![p(-4.5, 0.0), p(-1.2, 3.4), p(4.8, -3.4)],
            Stroke::new(1.8_f32, Color32::from_rgb(6, 10, 16)),
        ));
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
