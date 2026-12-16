//! Native egui interface for RimTune.

pub mod overview;
pub mod pedals;
pub mod profiles;
pub mod settings;
pub mod test;
pub mod wheel;
pub mod wheels;
pub mod widgets;

use crate::app::{short_model, HubApp, View};
use crate::hardware::Connection;
use crate::icons::{self, Icon};
use crate::model::{LICENSE_URL, REPO_URL};
use crate::theme::{self, Palette};
use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, Context, CornerRadius, Frame, Id, Layout, Margin,
    Order, Pos2, Rect, RichText, ScrollArea, Sense, SidePanel, Stroke, Ui, Vec2,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn modal_frame() -> Frame {
    Frame::new()
        .fill(theme::PANEL_2)
        .stroke(Stroke::new(1.0_f32, theme::border_strong()))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(22))
        .shadow(theme::popup_shadow())
}

impl HubApp {
    pub fn root_ui(&mut self, ctx: &Context, pal: Palette) {
        SidePanel::left("hub_sidebar")
            .exact_width(258.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(Margin::symmetric(16, 16)),
            )
            .show(ctx, |ui| {
                self.sidebar_ui(ui, pal);
            });

        CentralPanel::default()
            .frame(Frame::new().fill(theme::BG).inner_margin(Margin {
                left: 26,
                right: 14,
                top: 14,
                bottom: 0,
            }))
            .show(ctx, |ui| {
                self.topbar_ui(ui, pal);
                ui.add_space(10.0);
                let (line_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width() - 12.0, 1.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(line_rect, 0, theme::border());
                ui.add_space(14.0);

                ScrollArea::vertical()
                    .id_salt("hub_main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width() - 12.0);
                        match self.view {
                            View::Overview => self.overview_ui(ui, pal),
                            View::Wheel => self.wheel_ui(ui, pal),
                            View::Test => self.test_ui(ui, pal),
                            View::Pedals => self.pedals_ui(ui, pal),
                            View::Profiles => self.profiles_ui(ui, pal),
                            View::Wheels => self.wheels_ui(ui, pal),
                            View::Settings => self.settings_ui(ui, pal),
                        }
                        ui.add_space(26.0);
                    });
            });

        self.profile_editor_modal(ctx, pal);
        self.confirm_modal(ctx, pal);
        self.toasts_ui(ctx, pal);
    }

    // -----------------------------------------------------------------------
    // Top bar
    // -----------------------------------------------------------------------

    fn topbar_ui(&mut self, ui: &mut Ui, pal: Palette) {
        let width = ui.available_width() - 12.0;
        ui.allocate_ui_with_layout(
            Vec2::new(width, 48.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new("Active profile")
                        .font(theme::medium(12.5))
                        .color(theme::MUTED),
                );
                ui.add_space(2.0);

                let active_id = self.state.active_profile_id.clone();
                let active_name = self.state.active_profile().name.clone();
                let profiles: Vec<(String, String)> = self
                    .state
                    .profiles
                    .iter()
                    .map(|p| (p.id.clone(), p.name.clone()))
                    .collect();
                let mut picked: Option<String> = None;

                egui::ComboBox::from_id_salt("topbar_profile_picker")
                    .width(212.0)
                    .selected_text(
                        RichText::new(active_name)
                            .font(theme::semibold(13.0))
                            .color(theme::TEXT),
                    )
                    .show_ui(ui, |ui| {
                        ui.set_min_width(212.0);
                        for (id, name) in &profiles {
                            let selected = *id == active_id;
                            let text = RichText::new(name)
                                .font(if selected {
                                    theme::semibold(13.0)
                                } else {
                                    theme::medium(13.0)
                                })
                                .color(if selected { pal.accent_2 } else { theme::TEXT });
                            if ui.selectable_label(selected, text).clicked() {
                                picked = Some(id.clone());
                            }
                        }
                    });
                if let Some(id) = picked {
                    self.select_profile(&id);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let dot = self.connection_dot(pal);
                    let text = self.topbar_connection_text();
                    conn_pill(ui, &text, dot);
                    if self.state.options.demo_input {
                        widgets::pill_with_dot(
                            ui,
                            "Simulated input",
                            theme::WARNING,
                            theme::alpha(theme::WARNING, 22),
                            theme::WARNING,
                        );
                    }
                });
            },
        );
    }

    // -----------------------------------------------------------------------
    // Sidebar
    // -----------------------------------------------------------------------

    fn sidebar_ui(&mut self, ui: &mut Ui, pal: Palette) {
        // Brand lockup.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(11), theme::alpha(pal.accent, 34));
            icons::draw_icon(
                painter,
                Icon::Wheel,
                Rect::from_center_size(rect.center(), Vec2::splat(22.0)),
                pal.accent,
            );
            ui.vertical(|ui| {
                ui.add_space(1.0);
                ui.label(
                    RichText::new("RimTune")
                        .font(theme::bold(15.0))
                        .color(theme::TEXT),
                );
                ui.add_space(-3.0);
                ui.label(
                    RichText::new("Unofficial wheel control")
                        .font(theme::regular(11.5))
                        .color(theme::MUTED),
                );
            });
        });

        ui.add_space(16.0);
        self.sidebar_device_card(ui, pal);
        ui.add_space(18.0);

        let profiles_count = self.state.profiles.len();
        let mut clicked_view: Option<View> = None;

        for view in [
            View::Overview,
            View::Wheel,
            View::Test,
            View::Pedals,
            View::Profiles,
            View::Wheels,
            View::Settings,
        ] {
            let badge = if view == View::Profiles {
                Some(profiles_count.to_string())
            } else {
                None
            };
            if nav_item(ui, view.icon(), view.title(), self.view == view, badge, pal.accent)
                .clicked()
            {
                clicked_view = Some(view);
            }
        }
        if let Some(view) = clicked_view {
            self.view = view;
        }

        // Push the footer to the bottom of the sidebar.
        let reserve = 168.0;
        let remaining = ui.available_height();
        if remaining > reserve {
            ui.add_space(remaining - reserve);
        } else {
            ui.add_space(12.0);
        }

        let dot = self.connection_dot(pal);
        Frame::new()
            .fill(theme::PANEL_2)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.4, dot);
                    ui.label(
                        RichText::new(self.mode_title())
                            .font(theme::semibold(12.5))
                            .color(theme::TEXT),
                    );
                });
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(self.mode_description())
                            .font(theme::regular(12.0))
                            .color(theme::MUTED),
                    )
                    .wrap(),
                );
            });

        ui.add_space(10.0);
        ui.label(
            RichText::new(format!("v{APP_VERSION}  \u{00b7}  GNU GPL v3.0"))
                .font(theme::medium(10.5))
                .color(theme::MUTED_2),
        );
        ui.add_space(1.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.hyperlink_to(
                RichText::new("Source code")
                    .font(theme::medium(11.0))
                    .color(theme::MUTED),
                REPO_URL,
            );
            ui.hyperlink_to(
                RichText::new("License")
                    .font(theme::medium(11.0))
                    .color(theme::MUTED),
                LICENSE_URL,
            );
        });
    }

    fn sidebar_device_card(&mut self, ui: &mut Ui, pal: Palette) {
        let mut want_connect = false;
        let mut want_disconnect = false;

        Frame::new()
            .fill(theme::PANEL_2)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                let (title, subtitle) = match &self.snapshot.connection {
                    Connection::Connected { info, .. } => {
                        (short_model(&info.name).to_string(), info.mode.clone())
                    }
                    Connection::Searching { .. } => (
                        "No wheel".to_string(),
                        "Searching USB\u{2026}".to_string(),
                    ),
                    Connection::Error { .. } => {
                        ("No wheel".to_string(), "HID connection error".to_string())
                    }
                    Connection::Idle => (
                        "No wheel".to_string(),
                        "Not connected \u{00b7} real hardware".to_string(),
                    ),
                };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(rect, CornerRadius::same(11), theme::alpha(pal.accent, 26));
                    icons::draw_icon(
                        painter,
                        Icon::Wheel,
                        Rect::from_center_size(rect.center(), Vec2::splat(23.0)),
                        pal.accent,
                    );
                    ui.vertical(|ui| {
                        ui.add_space(1.0);
                        ui.label(
                            RichText::new(title)
                                .font(theme::semibold(13.5))
                                .color(theme::TEXT),
                        );
                        ui.add_space(-3.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(subtitle)
                                    .font(theme::regular(12.0))
                                    .color(theme::MUTED),
                            )
                            .truncate(),
                        );
                    });
                });

                ui.add_space(9.0);

                let dot = self.connection_dot(pal);
                let (status, button_icon, button_tip, disconnect) = match &self.snapshot.connection {
                    Connection::Connected { info, .. } => (
                        format!("Connected \u{00b7} {}", info.usb_id()),
                        Icon::Stop,
                        "Disconnect from the wheel",
                        true,
                    ),
                    Connection::Searching { .. } => (
                        "Searching\u{2026}".to_string(),
                        Icon::Stop,
                        "Stop searching for the wheel",
                        true,
                    ),
                    Connection::Error { .. } => (
                        "HID error".to_string(),
                        Icon::Refresh,
                        "Retry the HID connection",
                        false,
                    ),
                    Connection::Idle => (
                        "Not connected".to_string(),
                        Icon::Play,
                        "Connect to the wheel",
                        false,
                    ),
                };

                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.4, dot);
                    ui.label(
                        RichText::new(status)
                            .font(theme::medium(11.5))
                            .color(theme::TEXT_2),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_button(ui, button_icon, 30.0, theme::TEXT, button_tip, true)
                            .clicked()
                        {
                            if disconnect {
                                want_disconnect = true;
                            } else {
                                want_connect = true;
                            }
                        }
                    });
                });
            });

        if want_disconnect {
            self.disconnect_wheel();
        }
        if want_connect {
            self.connect_wheel();
        }
    }

    // -----------------------------------------------------------------------
    // Toasts
    // -----------------------------------------------------------------------

    fn toasts_ui(&mut self, ctx: &Context, pal: Palette) {
        let reduce = self.state.options.reduce_motion;
        let lifetime = if reduce { 2.2 } else { 3.8 };
        self.toasts
            .retain(|toast| toast.created.elapsed().as_secs_f32() < lifetime);
        if self.toasts.is_empty() {
            return;
        }
        let toasts = self.toasts.clone();

        egui::Area::new(Id::new("hub_toasts"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -18.0))
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                    for toast in &toasts {
                        let age = toast.created.elapsed().as_secs_f32();
                        let fade = if reduce {
                            1.0
                        } else {
                            ((lifetime - age) / 0.45).clamp(0.0, 1.0)
                        };
                        let accent = if toast.error {
                            theme::DANGER
                        } else {
                            pal.accent
                        };
                        let text_color = theme::alpha(theme::TEXT, (255.0 * fade).clamp(0.0, 255.0) as u8);
                        let fill = theme::alpha(
                            theme::mix(theme::PANEL_2, accent, 0.12),
                            (255.0 * fade).clamp(0.0, 255.0) as u8,
                        );
                        Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, theme::alpha(accent, (130.0 * fade) as u8)))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::symmetric(12, 10))
                            .shadow(theme::popup_shadow())
                            .show(ui, |ui| {
                                ui.set_max_width(330.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let (rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(18.0),
                                        Sense::hover(),
                                    );
                                    let icon = if toast.error {
                                        Icon::Info
                                    } else {
                                        Icon::Check
                                    };
                                    icons::draw_icon(
                                        ui.painter(),
                                        icon,
                                        Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                                        theme::alpha(accent, (255.0 * fade).clamp(0.0, 255.0) as u8),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&toast.text)
                                                .font(theme::medium(12.5))
                                                .color(text_color),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                        ui.add_space(7.0);
                    }
                });
            });
    }
}

// ---------------------------------------------------------------------------
// Shared shell helpers
// ---------------------------------------------------------------------------

fn conn_pill(ui: &mut Ui, text: &str, dot: Color32) {
    Frame::new()
        .fill(theme::mix(theme::PANEL_2, dot, 0.10))
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                ui.spacing_mut().interact_size.y = 16.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.3, dot);
                ui.label(
                    RichText::new(text)
                        .font(theme::semibold(12.5))
                        .color(theme::TEXT),
                );
            });
        });
}

fn nav_item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    active: bool,
    badge: Option<String>,
    accent: Color32,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();

    let bg = if active {
        theme::alpha(accent, 26)
    } else if hovered {
        theme::PANEL_2
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(11), bg);
    }

    let icon_color = if active {
        accent
    } else if hovered {
        theme::TEXT
    } else {
        theme::MUTED
    };
    icons::draw_icon(
        painter,
        icon,
        Rect::from_center_size(
            Pos2::new(rect.left() + 25.0, rect.center().y),
            Vec2::splat(17.0),
        ),
        icon_color,
    );

    let text_color = if active || hovered {
        theme::TEXT
    } else {
        theme::TEXT_2
    };
    painter.text(
        Pos2::new(rect.left() + 43.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::semibold(13.5),
        text_color,
    );

    if let Some(badge) = badge {
        let galley = painter.layout_no_wrap(
            badge,
            theme::semibold(10.5),
            if active { theme::TEXT } else { theme::MUTED },
        );
        let w = galley.size().x + 14.0;
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 9.0 - w / 2.0, rect.center().y),
            Vec2::new(w, 19.0),
        );
        painter.rect_filled(
            pill_rect,
            CornerRadius::same(10),
            if active {
                theme::alpha(accent, 44)
            } else {
                theme::PANEL_3
            },
        );
        painter.galley(
            Pos2::new(
                pill_rect.left() + 7.0,
                pill_rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            theme::MUTED,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Consistent two-column split with a fixed gutter. Returns the left column
/// width so callers can size visuals when needed.
pub fn split_widths(ui: &Ui, gap: f32, left_fraction: f32) -> (f32, f32) {
    let total = ui.available_width();
    let left = ((total - gap) * left_fraction).floor().max(220.0);
    let right = (total - gap - left).max(200.0);
    (left, right)
}

/// Render a card-style sub-section header (title + subtitle on the left,
/// arbitrary status widget on the right). Returns the inner response of the
/// right side.
pub fn card_head(ui: &mut Ui, title: &str, subtitle: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        // Keep room for the status pill so long subtitles wrap before it.
        let text_width = (ui.available_width() - 130.0).max(120.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_width);
            ui.label(
                RichText::new(title)
                    .font(theme::semibold(15.0))
                    .color(theme::TEXT),
            );
            if !subtitle.is_empty() {
                ui.add_space(-3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(subtitle)
                            .font(theme::regular(11.5))
                            .color(theme::MUTED),
                    )
                    .wrap(),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
        });
    });
}

pub fn hint_text(ui: &mut Ui, text: &str) {
    // A plain top-down layout: column layouts would justify wrapped lines.
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.label(
            RichText::new(text)
                .font(theme::regular(12.0))
                .color(theme::MUTED),
        );
    });
}
