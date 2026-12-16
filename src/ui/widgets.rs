//! Reusable painted widgets that give the desktop app its own G HUB style.

use super::super::icons::{self, Icon};
use super::super::theme::{self, Palette};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy)]
pub enum ValueKind {
    Degrees,
    Percent,
    Raw,
    /// Milliseconds displayed as seconds (e.g. `1.0 s`).
    Millis,
}

pub fn format_value(value: f32, kind: ValueKind) -> String {
    match kind {
        ValueKind::Degrees => format!("{}\u{00b0}", value.round() as i32),
        ValueKind::Percent => format!("{}\u{0025}", value.round() as i32),
        ValueKind::Raw => format!("{:.0}", value),
        ValueKind::Millis => format!("{:.1} s", value / 1000.0),
    }
}

// ---------------------------------------------------------------------------
// Containers and typography
// ---------------------------------------------------------------------------

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(theme::PANEL)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn eyebrow(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(
        RichText::new(text)
            .font(theme::semibold(12.5))
            .color(color),
    );
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, theme::border());
    ui.add_space(8.0);
}

pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = 14.0;
            ui.label(RichText::new(text).font(theme::semibold(11.0)).color(fg));
        });
}

pub fn pill_with_dot(ui: &mut Ui, text: &str, fg: Color32, bg: Color32, dot: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().interact_size.y = 14.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.2, dot);
                ui.label(RichText::new(text).font(theme::semibold(11.0)).color(fg));
            });
        });
}

pub fn notice(ui: &mut Ui, icon: Icon, text: &str, fg: Color32, accent: Color32) {
    Frame::new()
        .fill(theme::alpha(accent, 22))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icons::icon_widget(ui, icon, 16.0, accent);
                ui.add(
                    egui::Label::new(
                        RichText::new(text).font(theme::regular(12.5)).color(fg),
                    )
                    .wrap(),
                );
            });
        });
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

pub fn primary_button(ui: &mut Ui, text: &str, accent: Color32, enabled: bool) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .font(theme::semibold(13.0))
            .color(Color32::from_rgb(5, 11, 18)),
    )
    .fill(accent)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(10))
    .min_size(Vec2::new(64.0, 36.0));
    ui.add_enabled(enabled, button).on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

pub fn secondary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .font(theme::semibold(13.0))
            .color(if enabled { theme::TEXT } else { theme::MUTED_2 }),
    )
    .fill(theme::PANEL_3)
    .stroke(Stroke::new(1.0_f32, theme::border_strong()))
    .corner_radius(CornerRadius::same(10))
    .min_size(Vec2::new(56.0, 36.0));
    ui.add_enabled(enabled, button).on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::Default
    })
}

pub fn danger_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .font(theme::semibold(13.0))
            .color(if enabled { theme::DANGER } else { theme::MUTED_2 }),
    )
    .fill(theme::alpha(theme::DANGER, 22))
    .stroke(Stroke::new(1.0_f32, theme::alpha(theme::DANGER, 80)))
    .corner_radius(CornerRadius::same(10))
    .min_size(Vec2::new(56.0, 36.0));
    ui.add_enabled(enabled, button)
}

pub fn ghost_button(ui: &mut Ui, text: &str, color: Color32) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(theme::semibold(12.5)).color(color))
            .frame(false)
            .min_size(Vec2::new(20.0, 26.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    fg: Color32,
    tip: &str,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let hovered = enabled && response.hovered();
    let bg = if !enabled {
        theme::PANEL_2
    } else if hovered {
        theme::PANEL_3
    } else {
        theme::PANEL_2
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(9), bg);
    if !enabled {
        painter.rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0_f32, theme::border()),
            StrokeKind::Inside,
        );
    }
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5));
    icons::draw_icon(
        painter,
        icon,
        icon_rect,
        if !enabled {
            theme::MUTED_2
        } else if hovered {
            theme::TEXT
        } else {
            fg
        },
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip)
    } else {
        response.on_hover_text(tip)
    }
}

/// Themed button with a painted icon and optional label.
pub fn icon_text_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    accent: Color32,
    primary: bool,
    enabled: bool,
    width: f32,
) -> Response {
    let height = 38.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), sense);
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let (bg, fg, border) = if primary {
        let base = if pressed { theme::mix(accent, Color32::BLACK, 0.15) } else if hovered { theme::mix(accent, Color32::WHITE, 0.12) } else { accent };
        (base, Color32::from_rgb(5, 11, 18), Color32::TRANSPARENT)
    } else {
        let base = if pressed { theme::mix(theme::PANEL_3, accent, 0.22) } else if hovered { theme::mix(theme::PANEL_3, accent, 0.12) } else { theme::PANEL_3 };
        let border = if hovered { theme::alpha(accent, 130) } else { theme::border_strong() };
        (
            base,
            if enabled { theme::TEXT } else { theme::MUTED_2 },
            if enabled { border } else { theme::border() },
        )
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), bg);
    if border != Color32::TRANSPARENT {
        painter.rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
    }
    let galley = painter.layout_no_wrap(label.to_string(), theme::semibold(13.0), fg);
    let icon_size = 16.0;
    let gap = if label.is_empty() { 0.0 } else { 7.0 };
    let total = icon_size + gap + galley.size().x;
    let start_x = rect.center().x - total / 2.0;
    let icon_rect = Rect::from_center_size(Pos2::new(start_x + icon_size / 2.0, rect.center().y), Vec2::splat(icon_size));
    icons::draw_icon(painter, icon, icon_rect, fg);
    if !label.is_empty() {
        painter.galley(
            Pos2::new(start_x + icon_size + gap, rect.center().y - galley.size().y / 2.0),
            galley,
            fg,
        );
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

// ---------------------------------------------------------------------------
// Switches, sliders, selectable chips
// ---------------------------------------------------------------------------

pub fn toggle(ui: &mut Ui, on: &mut bool, accent: Color32) -> Response {
    let desired = Vec2::new(42.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track = Rect::from_center_size(rect.center(), Vec2::new(42.0, 24.0));
    let bg = if *on {
        theme::mix(theme::PANEL_3, accent, t)
    } else if response.hovered() {
        theme::mix(theme::PANEL_3, theme::TEXT, 0.06)
    } else {
        theme::PANEL_3
    };
    let border = if *on { accent } else { theme::border_strong() };
    let painter = ui.painter();
    painter.rect_filled(track, CornerRadius::same(12), bg);
    painter.rect_stroke(track, CornerRadius::same(12), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    let knob_x = track.left() + 13.0 + (track.width() - 26.0) * t;
    let knob_color = if *on { Color32::from_rgb(8, 14, 20) } else { theme::TEXT_2 };
    painter.circle_filled(Pos2::new(knob_x, track.center().y + 0.5), 8.2, Color32::from_black_alpha(70));
    painter.circle_filled(Pos2::new(knob_x, track.center().y), 8.0, knob_color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Returns true when toggled.
pub fn toggle_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    value: &mut bool,
    accent: Color32,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let text_width = (ui.available_width() - 62.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(text_width);
            ui.label(RichText::new(title).font(theme::medium(13.5)).color(theme::TEXT));
            if !subtitle.is_empty() {
                ui.add_space(-2.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(subtitle).font(theme::regular(12.0)).color(theme::MUTED),
                    )
                    .wrap(),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let resp = toggle(ui, value, accent);
            changed = resp.changed();
        });
    });
    changed
}

fn slider_core(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    accent: Color32,
    kind: ValueKind,
    marks: &[f32],
    enabled: bool,
) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id(("slider", label));
    // Header row.
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::medium(13.0))
                .color(if enabled { theme::TEXT_2 } else { theme::MUTED_2 }),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            Frame::new()
                .fill(theme::alpha(accent, if enabled { 24 } else { 12 }))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format_value(*value, kind))
                            .font(theme::display_bold(16.0))
                            .color(if enabled { accent } else { theme::MUTED }),
                    );
                });
        });
    });
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 25.0),
        if enabled { Sense::click_and_drag() } else { Sense::hover() },
    );
    let response = response.interact(Sense::click_and_drag());
    let _ = id;
    let pad = 9.0;
    let left = rect.left() + pad;
    let right = rect.right() - pad;
    let span = (right - left).max(1.0);
    let _t = ((*value - min) / (max - min).max(0.001)).clamp(0.0, 1.0);

    if enabled && (response.dragged() || response.clicked()) {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let raw_t = ((pos.x - left) / span).clamp(0.0, 1.0);
            let raw = min + raw_t * (max - min);
            let snapped = if step > 0.0 {
                min + ((raw - min) / step).round() * step
            } else {
                raw
            };
            let new_value = snapped.clamp(min, max);
            if (new_value - *value).abs() > 0.0001 {
                *value = new_value;
                changed = true;
            }
        }
    }

    let t_now = ((*value - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
    let center_y = rect.center().y;
    let track = Rect::from_min_max(
        Pos2::new(left, center_y - 3.0),
        Pos2::new(right, center_y + 3.0),
    );
    let painter = ui.painter();
    painter.rect_filled(track, CornerRadius::same(3), theme::PANEL_3);
    let knob_x = left + span * t_now;
    if t_now > 0.001 {
        let fill = Rect::from_min_max(track.min, Pos2::new(knob_x, track.max.y));
        painter.rect_filled(fill, CornerRadius::same(3), if enabled { accent } else { theme::MUTED });
    }
    // Optional reference marks.
    for m in marks {
        let mt = ((*m - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
        let x = left + span * mt;
        let mark_rect = Rect::from_center_size(Pos2::new(x, center_y), Vec2::new(1.5, 10.0));
        painter.rect_filled(mark_rect, CornerRadius::same(1), theme::alpha(theme::TEXT, 38));
    }
    let hovered = enabled && response.hovered();
    if enabled {
        let glow_r = if hovered || response.dragged() { 11.5 } else { 9.5 };
        painter.circle_filled(
            Pos2::new(knob_x, center_y),
            glow_r + 2.0,
            theme::alpha(accent, if hovered || response.dragged() { 46 } else { 20 }),
        );
        painter.circle_filled(Pos2::new(knob_x, center_y + 1.0), 7.4, Color32::from_black_alpha(80));
        painter.circle_filled(Pos2::new(knob_x, center_y), 7.2, Color32::from_rgb(240, 247, 255));
        painter.circle_stroke(
            Pos2::new(knob_x, center_y),
            7.2,
            Stroke::new(2.6_f32, accent),
        );
    } else {
        painter.circle_filled(Pos2::new(knob_x, center_y), 6.5, theme::MUTED_2);
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    ui.add_space(4.0);
    changed
}

pub fn slider_u16(
    ui: &mut Ui,
    label: &str,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
    step: u16,
    accent: Color32,
    kind: ValueKind,
    marks: &[f32],
    enabled: bool,
) -> bool {
    let mut v = *value as f32;
    let changed = slider_core(
        ui,
        label,
        &mut v,
        *range.start() as f32,
        *range.end() as f32,
        step as f32,
        accent,
        kind,
        marks,
        enabled,
    );
    if changed {
        *value = (v.round() as u16).clamp(*range.start(), *range.end());
    }
    changed
}

#[allow(clippy::too_many_arguments)]
pub fn slider_u8(
    ui: &mut Ui,
    label: &str,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    step: u8,
    accent: Color32,
    kind: ValueKind,
    marks: &[f32],
    enabled: bool,
) -> bool {
    let mut v = *value as f32;
    let changed = slider_core(
        ui,
        label,
        &mut v,
        *range.start() as f32,
        *range.end() as f32,
        step as f32,
        accent,
        kind,
        marks,
        enabled,
    );
    if changed {
        *value = (v.round() as u8).clamp(*range.start(), *range.end());
    }
    changed
}

/// A row of selectable chips (e.g. 270°, 540°, ...). Returns Some(value) if clicked.
pub fn chips<T: Copy + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str)],
    selected: T,
    accent: Color32,
) -> Option<T> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (value, label) in options {
            let is_selected = *value == selected;
            let text = RichText::new(*label)
                .font(theme::semibold(12.0))
                .color(if is_selected { Color32::from_rgb(5, 11, 18) } else { theme::TEXT_2 });
            let btn = egui::Button::new(text)
                .fill(if is_selected { accent } else { theme::PANEL_2 })
                .stroke(if is_selected {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0_f32, theme::border())
                })
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(52.0, 30.0));
            if ui.add(btn).clicked() {
                picked = Some(*value);
            }
        }
    });
    picked
}

// ---------------------------------------------------------------------------
// Gauges and decorative painting
// ---------------------------------------------------------------------------

/// Paint a steering wheel with a position arc. `visual_angle_deg` is the
/// drawn rotation (-150..150 degrees), independent of the configured range.
pub fn paint_wheel(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    visual_angle_deg: f32,
    pal: Palette,
    _glow: f32,
    test_wobble: f32,
) {
    const TOP: f32 = -std::f32::consts::FRAC_PI_2;
    let rot = visual_angle_deg.to_radians();
    let accent = if test_wobble.abs() > 0.001 { theme::WARNING } else { pal.accent };
    let at = |theta: f32, r: f32| center + Vec2::new(theta.cos(), theta.sin()) * r;
    let arc = |from: f32, to: f32, r: f32, width: f32, color: Color32| {
        let steps = (((to - from).abs() * 40.0) as usize).max(2);
        let pts = (0..=steps)
            .map(|i| at(from + (to - from) * i as f32 / steps as f32, r))
            .collect();
        painter.add(Shape::line(pts, Stroke::new(width, color)));
    };

    // Position arc: how far the wheel is turned from center.
    let limit = 145f32.to_radians();
    let arc_r = radius * 1.13;
    let arc_w = (radius * 0.035).max(3.0);
    arc(TOP - limit, TOP + limit, arc_r, arc_w, theme::PANEL_3);
    if rot.abs() > 0.01 {
        arc(TOP, TOP + rot, arc_r, arc_w, accent);
    }
    painter.circle_filled(at(TOP + rot, arc_r), arc_w * 1.25, accent);

    // Spokes, drawn under the rim and hub so the joins stay clean.
    let rim_r = radius * 0.88;
    let rim_w = radius * 0.17;
    let hub_r = radius * 0.27;
    let metal = Color32::from_rgb(92, 99, 110);
    for (theta, half) in [(0.10f32, 0.085f32), (std::f32::consts::PI - 0.10, 0.085), (-TOP, 0.11)] {
        let dir = Vec2::new((theta + rot).cos(), (theta + rot).sin());
        let side = Vec2::new(-dir.y, dir.x);
        let (a, b) = (center + dir * hub_r * 0.6, center + dir * rim_r);
        let (wa, wb) = (radius * half * 1.5, radius * half);
        painter.add(Shape::convex_polygon(
            vec![a + side * wa, b + side * wb, b - side * wb, a - side * wa],
            metal,
            Stroke::NONE,
        ));
    }

    // Rim with a soft inner highlight and an accent band at top center.
    painter.circle_stroke(center, rim_r, Stroke::new(rim_w, Color32::from_rgb(52, 57, 66)));
    painter.circle_stroke(
        center,
        rim_r - rim_w * 0.30,
        Stroke::new(rim_w * 0.10, Color32::from_rgb(74, 81, 92)),
    );
    arc(TOP + rot - 0.07, TOP + rot + 0.07, rim_r, rim_w, accent);

    // Hub.
    painter.circle_filled(center, hub_r, Color32::from_rgb(52, 57, 66));
    painter.circle_filled(center, hub_r * 0.78, theme::BG_SOFT);
    for (i, color) in [theme::DANGER, theme::WARNING, theme::SUCCESS, pal.accent]
        .into_iter()
        .enumerate()
    {
        let theta = rot + i as f32 * std::f32::consts::FRAC_PI_2;
        painter.circle_filled(at(theta, hub_r * 0.42), hub_r * 0.12, color);
    }
}

/// Three vertical pedal bars. When `present` is false the values are shown as
/// unavailable rather than pretending the pedals are at 100 %.
pub fn pedal_bars(
    ui: &mut Ui,
    gas: f32,
    brake: f32,
    clutch: f32,
    present: bool,
    raw: Option<(u16, u16, u16)>,
    height: f32,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    let gap = 14.0;
    let col_w = ((rect.width() - gap * 2.0) / 3.0).max(30.0);
    let bars: [(&str, f32, Color32); 3] = [
        ("Throttle", gas, theme::SUCCESS),
        ("Brake", brake, Color32::from_rgb(255, 86, 110)),
        ("Clutch", clutch, theme::WARNING),
    ];
    let top_text_h = 34.0;
    let bottom_text_h = 38.0;
    let bar_top = rect.top() + top_text_h;
    let bar_bottom = rect.bottom() - bottom_text_h;
    let bar_h = (bar_bottom - bar_top).max(40.0);

    for (i, (label, value, color)) in bars.iter().enumerate() {
        let cx = rect.left() + i as f32 * (col_w + gap) + col_w / 2.0;
        let raw_v = raw
            .map(|r| match i {
                0 => r.0,
                1 => r.1,
                _ => r.2,
            })
            .unwrap_or(0);
        let value_text = if present {
            format!("{}\u{0025}", (value.clamp(0.0, 1.0) * 100.0).round() as i32)
        } else {
            "--".to_string()
        };
        painter.text(
            Pos2::new(cx, rect.top() + 4.0),
            Align2::CENTER_TOP,
            value_text,
            theme::display_bold(25.0),
            if present { *color } else { theme::MUTED_2 },
        );
        let track = Rect::from_center_size(
            Pos2::new(cx, bar_top + bar_h / 2.0),
            Vec2::new(col_w.min(86.0), bar_h),
        );
        painter.rect_filled(track, CornerRadius::same(13), theme::PANEL_2);
        painter.rect_stroke(
            track,
            CornerRadius::same(13),
            Stroke::new(1.0_f32, theme::border()),
            StrokeKind::Inside,
        );
        // Scale marks at 25 / 50 / 75 %.
        for frac in [0.25f32, 0.5, 0.75] {
            let y = track.bottom() - 4.0 - (track.height() - 8.0) * frac;
            painter.line_segment(
                [
                    Pos2::new(track.left() + 8.0, y),
                    Pos2::new(track.right() - 8.0, y),
                ],
                Stroke::new(1.0_f32, theme::alpha(theme::TEXT, 22)),
            );
        }
        if present {
            let v = value.clamp(0.0, 1.0);
            if v > 0.004 {
                let inner_h = (track.height() - 8.0) * v;
                let fill = Rect::from_min_max(
                    Pos2::new(track.left() + 4.0, track.bottom() - 4.0 - inner_h),
                    Pos2::new(track.right() - 4.0, track.bottom() - 4.0),
                );
                painter.rect_filled(fill, CornerRadius::same(10), *color);
                // subtle top gloss
                let gloss = Rect::from_min_max(
                    Pos2::new(fill.left() + 2.0, fill.top() + 2.0),
                    Pos2::new(fill.right() - 2.0, (fill.top() + 7.0).min(fill.bottom() - 2.0)),
                );
                if gloss.height() > 1.5 {
                    painter.rect_filled(gloss, CornerRadius::same(4), theme::alpha(Color32::WHITE, 30));
                }
            }
        } else {
            painter.text(
                Pos2::new(cx, track.center().y - 7.0),
                Align2::CENTER_CENTER,
                "No signal",
                theme::medium(11.0),
                theme::MUTED_2,
            );
        }
        painter.text(
            Pos2::new(cx, bar_bottom + 9.0),
            Align2::CENTER_TOP,
            *label,
            theme::semibold(11.0),
            theme::TEXT_2,
        );
        let raw_text = if raw.is_some() {
            format!("raw {raw_v:04}")
        } else {
            "raw ----".to_string()
        };
        painter.text(
            Pos2::new(cx, bar_bottom + 24.0),
            Align2::CENTER_TOP,
            raw_text,
            FontId::monospace(9.5),
            theme::MUTED,
        );
    }
}

/// Numbered lights for the live button mask, wrapped to the card width.
pub fn button_leds(ui: &mut Ui, mask: u32, count: u32, accent: Color32) {
    button_lights(ui, mask, 0, count, accent);
}

/// Like `button_leds`, but buttons already seen working stay green.
pub fn button_lights(ui: &mut Ui, mask: u32, seen: u32, count: u32, accent: Color32) {
    let width = ui.available_width();
    let cell = 28.0;
    let per_row = ((width / cell) as u32).clamp(1, count.max(1));
    let rows = count.div_ceil(per_row);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, rows as f32 * cell), Sense::hover());
    let painter = ui.painter();
    for i in 0..count {
        let center = rect.min
            + Vec2::new(
                (i % per_row) as f32 * cell + 11.0,
                (i / per_row) as f32 * cell + cell / 2.0,
            );
        let on = mask & (1 << i) != 0;
        let tested = seen & (1 << i) != 0;
        let fill = if on {
            accent
        } else if tested {
            theme::alpha(theme::SUCCESS, 60)
        } else {
            theme::PANEL_2
        };
        painter.circle_filled(center, 11.0, fill);
        painter.text(
            center,
            Align2::CENTER_CENTER,
            format!("{}", i + 1),
            theme::semibold(10.0),
            if on {
                theme::BG
            } else if tested {
                theme::SUCCESS
            } else {
                theme::MUTED
            },
        );
    }
}

/// Horizontal mini meters used in the overview telemetry column.
pub fn mini_pedal_row(ui: &mut Ui, label: &str, value: f32, color: Color32, present: bool) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [58.0, 18.0],
            egui::Label::new(RichText::new(label).font(theme::medium(12.0)).color(theme::MUTED))
                .halign(Align::Min),
        );
        let width = (ui.available_width() - 46.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
        let painter = ui.painter();
        let track = Rect::from_min_max(
            Pos2::new(rect.left(), rect.center().y - 3.0),
            Pos2::new(rect.right() - 36.0, rect.center().y + 3.0),
        );
        painter.rect_filled(track, CornerRadius::same(3), theme::PANEL_3);
        if present {
            let fill = Rect::from_min_max(
                track.min,
                Pos2::new(track.left() + track.width() * value.clamp(0.0, 1.0), track.max.y),
            );
            painter.rect_filled(fill, CornerRadius::same(3), color);
        }
        let text = if present {
            format!("{:>3.0}\u{0025}", value.clamp(0.0, 1.0) * 100.0)
        } else {
            "--".to_string()
        };
        painter.text(
            Pos2::new(rect.right(), rect.center().y),
            Align2::RIGHT_CENTER,
            text,
            theme::semibold(11.0),
            if present { theme::TEXT_2 } else { theme::MUTED_2 },
        );
    });
}

/// Small status row: colored dot, title on the left, value on the right.
pub fn status_row(ui: &mut Ui, label: &str, value: &str, dot: Option<Color32>) {
    ui.horizontal(|ui| {
        if let Some(color) = dot {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 3.2, color);
        }
        ui.label(RichText::new(label).font(theme::regular(13.0)).color(theme::MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let v = if dot.is_some() { theme::TEXT } else { theme::TEXT_2 };
            ui.add(
                egui::Label::new(RichText::new(value).font(theme::medium(12.5)).color(v)).truncate(),
            );
        });
    });
}
