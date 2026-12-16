//! Visual language for RimTune: neutral dark surfaces, one accent.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, TextStyle, Visuals,
};
use std::sync::Arc;

// Core surfaces (opaque colours can be used in const contexts).
pub const BG: Color32 = Color32::from_rgb(14, 16, 19);
pub const BG_SOFT: Color32 = Color32::from_rgb(18, 21, 25);
pub const PANEL: Color32 = Color32::from_rgb(24, 27, 32);
pub const PANEL_2: Color32 = Color32::from_rgb(32, 36, 43);
pub const PANEL_3: Color32 = Color32::from_rgb(43, 48, 57);
pub const TEXT: Color32 = Color32::from_rgb(243, 245, 248);
pub const TEXT_2: Color32 = Color32::from_rgb(203, 208, 216);
pub const MUTED: Color32 = Color32::from_rgb(155, 162, 173);
pub const MUTED_2: Color32 = Color32::from_rgb(124, 132, 144);
pub const DANGER: Color32 = Color32::from_rgb(255, 107, 117);
pub const WARNING: Color32 = Color32::from_rgb(247, 185, 85);
pub const SUCCESS: Color32 = Color32::from_rgb(74, 210, 149);

pub const F_REGULAR: &str = "hub-inter-regular";
pub const F_MEDIUM: &str = "hub-inter-medium";
pub const F_SEMI: &str = "hub-inter-semibold";
pub const F_BOLD: &str = "hub-inter-bold";

pub fn border() -> Color32 {
    alpha(TEXT, 20)
}

pub fn border_strong() -> Color32 {
    alpha(TEXT, 44)
}

pub fn alpha(color: Color32, a: u8) -> Color32 {
    // gamma_multiply keeps the hue clean; unmultiplied blending turned faint
    // tints into muddy browns.
    color.gamma_multiply(a as f32 / 255.0)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub accent: Color32,
    pub accent_2: Color32,
    pub key: &'static str,
    pub label: &'static str,
}

pub fn palette(key: &str) -> Palette {
    match key {
        "crimson" => Palette {
            accent: Color32::from_rgb(255, 77, 94),
            accent_2: Color32::from_rgb(255, 154, 164),
            key: "crimson",
            label: "Crimson",
        },
        "emerald" => Palette {
            accent: Color32::from_rgb(47, 230, 165),
            accent_2: Color32::from_rgb(155, 247, 214),
            key: "emerald",
            label: "Emerald",
        },
        "violet" => Palette {
            accent: Color32::from_rgb(154, 123, 255),
            accent_2: Color32::from_rgb(201, 184, 255),
            key: "violet",
            label: "Violet",
        },
        "amber" => Palette {
            accent: Color32::from_rgb(255, 178, 36),
            accent_2: Color32::from_rgb(255, 217, 138),
            key: "amber",
            label: "Amber",
        },
        _ => Palette {
            accent: Color32::from_rgb(77, 163, 255),
            accent_2: Color32::from_rgb(143, 199, 255),
            key: "blue",
            label: "Blue",
        },
    }
}

pub fn parse_hex_color(hex: &str) -> Color32 {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    palette("blue").accent
}

pub fn family(name: &str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

pub fn font(size: f32, name: &str) -> FontId {
    FontId::new(size, family(name))
}

pub fn regular(size: f32) -> FontId {
    font(size, F_REGULAR)
}
pub fn medium(size: f32) -> FontId {
    font(size, F_MEDIUM)
}
pub fn semibold(size: f32) -> FontId {
    font(size, F_SEMI)
}
pub fn bold(size: f32) -> FontId {
    font(size, F_BOLD)
}
/// Numbers and readouts.
pub fn display_bold(size: f32) -> FontId {
    font(size * 0.84, F_BOLD)
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let entries: [(&str, &[u8]); 4] = [
        (F_REGULAR, include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        (F_MEDIUM, include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        (F_SEMI, include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        (F_BOLD, include_bytes!("../assets/fonts/Inter-Bold.ttf")),
    ];
    for (name, bytes) in entries {
        fonts
            .font_data
            .insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }

    let mut proportional = vec![F_REGULAR.to_string(), F_MEDIUM.to_string()];
    if fonts.families.contains_key(&FontFamily::Proportional) {
        for fallback in fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default()
        {
            if !proportional.contains(&fallback) && fallback != "Ubuntu-Light" {
                proportional.push(fallback);
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    for name in [
        F_REGULAR,
        F_MEDIUM,
        F_SEMI,
        F_BOLD,
    ] {
        fonts.families.insert(family(name), vec![name.to_string()]);
    }
    ctx.set_fonts(fonts);
}

fn shadow(offset: [i8; 2], blur: u8, color: Color32) -> Shadow {
    Shadow {
        offset,
        blur,
        spread: 0,
        color,
    }
}

pub fn popup_shadow() -> Shadow {
    shadow([0, 14], 48, Color32::from_black_alpha(160))
}

pub fn apply_style(ctx: &egui::Context, p: Palette) {
    // Windows light mode would otherwise switch egui to its own light style.
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style()).clone();

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL_2;
    visuals.window_stroke = Stroke::new(1.0_f32, border_strong());
    visuals.window_corner_radius = egui::CornerRadius::same(16);
    visuals.window_shadow = shadow([0, 14], 48, Color32::from_black_alpha(150));
    visuals.popup_shadow = shadow([0, 10], 36, Color32::from_black_alpha(150));
    visuals.menu_corner_radius = egui::CornerRadius::same(12);
    visuals.extreme_bg_color = PANEL;
    visuals.faint_bg_color = PANEL_2;
    visuals.code_bg_color = PANEL_2;
    visuals.override_text_color = None;
    visuals.hyperlink_color = p.accent_2;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = DANGER;
    visuals.selection.bg_fill = alpha(p.accent, 80);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, p.accent_2);

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL_2;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, border());
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_2);
    w.noninteractive.corner_radius = egui::CornerRadius::same(10);
    w.noninteractive.expansion = 0.0;

    w.inactive.bg_fill = PANEL_3;
    w.inactive.weak_bg_fill = PANEL_3;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, border());
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_2);
    w.inactive.corner_radius = egui::CornerRadius::same(10);
    w.inactive.expansion = 0.0;

    w.hovered.bg_fill = mix(PANEL_3, p.accent, 0.16);
    w.hovered.weak_bg_fill = mix(PANEL_3, p.accent, 0.16);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, alpha(p.accent, 130));
    w.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.hovered.corner_radius = egui::CornerRadius::same(10);
    w.hovered.expansion = 0.0;

    w.active.bg_fill = mix(PANEL_3, p.accent, 0.30);
    w.active.weak_bg_fill = mix(PANEL_3, p.accent, 0.30);
    w.active.bg_stroke = Stroke::new(1.0_f32, alpha(p.accent, 190));
    w.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.active.corner_radius = egui::CornerRadius::same(10);
    w.active.expansion = 0.0;

    w.open.bg_fill = PANEL_3;
    w.open.weak_bg_fill = PANEL_3;
    w.open.bg_stroke = Stroke::new(1.0_f32, border_strong());
    w.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.open.corner_radius = egui::CornerRadius::same(10);
    w.open.expansion = 0.0;

    style.visuals = visuals;
    style.text_styles.insert(TextStyle::Body, regular(14.0));
    style.text_styles.insert(TextStyle::Button, medium(13.5));
    style.text_styles.insert(TextStyle::Heading, bold(24.0));
    style.text_styles.insert(TextStyle::Small, medium(11.5));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));

    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(13.0, 8.0);
    style.spacing.interact_size = egui::vec2(40.0, 24.0);
    style.spacing.window_margin = egui::Margin::same(16);
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}
