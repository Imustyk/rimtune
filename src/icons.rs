//! Small vector icon set painted directly with egui's painter.

use super::theme;
use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Grid,
    Wheel,
    Pedals,
    Layers,
    Sliders,
    Flag,
    Truck,
    Gamepad,
    Gauge,
    Bolt,
    Rotate,
    Shield,
    Close,
    Check,
    Plus,
    Trash,
    Edit,
    Copy,
    Download,
    Upload,
    Refresh,
    Info,
    Play,
    Stop,
    Lock,
    ChevronDown,
}

/// Paint `icon` centred inside `rect`.
pub fn draw_icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let side = rect.width().min(rect.height());
    let scale = side / 24.0;
    let origin = rect.center() - Vec2::splat(12.0 * scale);
    let p = |x: f32, y: f32| -> Pos2 { origin + Vec2::new(x * scale, y * scale) };
    let w = (1.9 * scale).max(1.25);
    let line_stroke = Stroke::new(w, color);
    let thin = Stroke::new((1.6 * scale).max(1.0), color);

    let poly = |pts: &[(f32, f32)]| -> Vec<Pos2> { pts.iter().map(|(x, y)| p(*x, *y)).collect() };
    let line = |pts: &[(f32, f32)]| {
        painter.add(Shape::line(poly(pts), line_stroke));
    };
    let closed = |pts: &[(f32, f32)], stroke: Stroke| {
        painter.add(Shape::closed_line(poly(pts), stroke));
    };
    let circle = |cx: f32, cy: f32, r: f32| {
        painter.circle_stroke(p(cx, cy), r * scale, line_stroke);
    };
    let dot = |cx: f32, cy: f32, r: f32| {
        painter.circle_filled(p(cx, cy), r * scale, color);
    };
    let rect_stroke = |x1: f32, y1: f32, x2: f32, y2: f32, r: f32, stroke: Stroke| {
        painter.rect_stroke(
            Rect::from_min_max(p(x1, y1), p(x2, y2)),
            CornerRadius::same((r * scale).round().clamp(0.0, 255.0) as u8),
            stroke,
            StrokeKind::Inside,
        );
    };
    let rect_fill = |x1: f32, y1: f32, x2: f32, y2: f32, r: f32| {
        painter.rect_filled(
            Rect::from_min_max(p(x1, y1), p(x2, y2)),
            CornerRadius::same((r * scale).round().clamp(0.0, 255.0) as u8),
            color,
        );
    };

    match icon {
        Icon::Grid => {
            rect_fill(3.0, 3.0, 10.0, 10.0, 1.8);
            rect_fill(14.0, 3.0, 21.0, 10.0, 1.8);
            rect_fill(3.0, 14.0, 10.0, 21.0, 1.8);
            rect_fill(14.0, 14.0, 21.0, 21.0, 1.8);
        }
        Icon::Wheel => {
            circle(12.0, 12.0, 9.0);
            dot(12.0, 12.0, 2.3);
            line(&[(12.0, 14.3), (12.0, 21.0)]);
            line(&[(10.2, 12.0), (4.0, 8.8)]);
            line(&[(13.8, 12.0), (20.0, 8.8)]);
        }
        Icon::Pedals => {
            closed(&[(5.0, 4.0), (8.0, 4.0), (8.5, 16.0), (4.5, 16.0)], thin);
            closed(&[(10.5, 4.0), (13.5, 4.0), (14.0, 16.0), (10.0, 16.0)], thin);
            closed(&[(16.0, 4.0), (19.0, 4.0), (19.5, 16.0), (15.5, 16.0)], thin);
            line(&[(3.0, 20.0), (21.0, 20.0)]);
        }
        Icon::Layers => {
            closed(&[(12.0, 2.5), (21.0, 7.5), (12.0, 12.5), (3.0, 7.5)], thin);
            let lower = |y: f32| {
                painter.add(Shape::line(
                    poly(&[(3.0, y), (12.0, y + 5.0), (21.0, y)]),
                    thin,
                ));
            };
            lower(11.5);
            lower(16.0);
        }
        Icon::Sliders => {
            for x in [5.0f32, 12.0, 19.0] {
                painter.add(Shape::line(poly(&[(x, 3.5), (x, 20.5)]), thin));
            }
            painter.circle_filled(p(5.0, 9.0), 2.3 * scale, theme::PANEL);
            dot(5.0, 9.0, 1.8);
            painter.circle_filled(p(12.0, 15.0), 2.3 * scale, theme::PANEL);
            dot(12.0, 15.0, 1.8);
            painter.circle_filled(p(19.0, 7.0), 2.3 * scale, theme::PANEL);
            dot(19.0, 7.0, 1.8);
        }
        Icon::Flag => {
            line(&[(5.5, 21.0), (5.5, 4.0)]);
            closed(&[(5.5, 4.0), (18.0, 4.0), (15.5, 8.5), (18.0, 13.0), (5.5, 13.0)], thin);
        }
        Icon::Truck => {
            closed(&[(3.0, 6.0), (14.0, 6.0), (14.0, 15.0), (3.0, 15.0)], thin);
            line(&[(14.0, 9.0), (18.0, 9.0), (21.0, 12.0), (21.0, 15.0), (14.0, 15.0)]);
            circle(7.0, 17.5, 2.1);
            circle(17.0, 17.5, 2.1);
        }
        Icon::Gamepad => {
            rect_stroke(3.0, 7.0, 21.0, 18.0, 5.0, thin);
            line(&[(8.0, 10.3), (8.0, 14.5)]);
            line(&[(5.9, 12.4), (10.1, 12.4)]);
            dot(15.6, 11.5, 1.0);
            dot(17.6, 13.6, 1.0);
        }
        Icon::Gauge => {
            let mut pts = Vec::new();
            for i in 0..=24 {
                let t = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 24.0;
                pts.push(p(12.0 + 8.2 * t.cos(), 15.5 + 8.2 * t.sin()));
            }
            painter.add(Shape::line(pts, thin));
            line(&[(12.0, 15.5), (16.2, 11.2)]);
            dot(12.0, 15.5, 1.5);
        }
        Icon::Bolt => {
            closed(
                &[
                    (13.0, 2.0),
                    (4.0, 14.0),
                    (11.0, 14.0),
                    (10.0, 22.0),
                    (20.0, 10.0),
                    (13.0, 10.0),
                ],
                thin,
            );
        }
        Icon::Rotate => {
            let center = p(12.0, 12.0);
            let mut pts = Vec::new();
            for i in 0..=20 {
                let t = (-0.35 + 1.55 * std::f32::consts::PI * i as f32 / 20.0)
                    - 0.6;
                let v = Vec2::new(t.cos(), t.sin()) * (8.0 * scale);
                pts.push(center + v);
            }
            painter.add(Shape::line(pts.clone(), thin));
            // Arrow head at the start of the arc.
            if let Some(&start) = pts.first() {
                let dir = (center - start).normalized();
                let tangent = Vec2::new(-dir.y, dir.x);
                let tip = start - dir * 0.0;
                let a = tip - tangent * (3.2 * scale) - dir * (2.4 * scale);
                let b = tip + tangent * (3.2 * scale) - dir * (2.4 * scale);
                painter.add(Shape::line(vec![a, tip, b], thin));
            }
        }
        Icon::Shield => {
            closed(
                &[
                    (12.0, 3.0),
                    (4.5, 6.0),
                    (4.5, 11.5),
                    (7.0, 16.0),
                    (12.0, 20.5),
                    (17.0, 16.0),
                    (19.5, 11.5),
                    (19.5, 6.0),
                ],
                thin,
            );
            line(&[(9.0, 12.0), (11.5, 14.5), (15.5, 9.5)]);
        }
        Icon::Close => {
            line(&[(6.0, 6.0), (18.0, 18.0)]);
            line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
        Icon::Check => {
            line(&[(5.0, 12.5), (10.0, 17.0), (19.0, 7.0)]);
        }
        Icon::Plus => {
            line(&[(12.0, 5.0), (12.0, 19.0)]);
            line(&[(5.0, 12.0), (19.0, 12.0)]);
        }
        Icon::Trash => {
            line(&[(4.0, 6.5), (20.0, 6.5)]);
            line(&[(9.0, 6.5), (9.0, 4.0), (15.0, 4.0), (15.0, 6.5)]);
            line(&[(6.5, 6.5), (7.5, 20.0), (16.5, 20.0), (17.5, 6.5)]);
            line(&[(10.0, 10.5), (10.0, 16.5)]);
            line(&[(14.0, 10.5), (14.0, 16.5)]);
        }
        Icon::Edit => {
            line(&[(12.0, 20.0), (21.0, 20.0)]);
            closed(
                &[
                    (16.5, 3.5),
                    (20.5, 7.5),
                    (8.0, 20.0),
                    (3.5, 21.0),
                    (4.5, 16.5),
                ],
                thin,
            );
            line(&[(14.5, 5.5), (18.5, 9.5)]);
        }
        Icon::Copy => {
            rect_stroke(9.0, 9.0, 20.0, 20.0, 2.2, thin);
            painter.add(Shape::line(
                poly(&[(5.0, 15.0), (3.0, 15.0), (3.0, 3.0), (15.0, 3.0), (15.0, 5.0)]),
                thin,
            ));
        }
        Icon::Download => {
            line(&[(12.0, 3.5), (12.0, 15.0)]);
            line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            line(&[(5.0, 20.5), (19.0, 20.5)]);
        }
        Icon::Upload => {
            line(&[(12.0, 16.0), (12.0, 4.5)]);
            line(&[(7.0, 9.5), (12.0, 4.5), (17.0, 9.5)]);
            line(&[(5.0, 20.5), (19.0, 20.5)]);
        }
        Icon::Refresh => {
            let center = p(12.0, 12.0);
            for (start, end) in [(0.4f32, 2.9f32), (3.55, 6.05)] {
                let mut pts = Vec::new();
                for i in 0..=16 {
                    let t = start + (end - start) * i as f32 / 16.0;
                    pts.push(center + Vec2::new(t.cos(), t.sin()) * (8.0 * scale));
                }
                painter.add(Shape::line(pts.clone(), thin));
                if let Some(&tip) = pts.last() {
                    let dir = (tip - center).normalized();
                    let tangent = Vec2::new(-dir.y, dir.x);
                    let a = tip - tangent * (3.0 * scale) - dir * (2.4 * scale);
                    let b = tip + tangent * (3.0 * scale) - dir * (2.4 * scale);
                    painter.add(Shape::line(vec![a, tip, b], thin));
                }
            }
        }
        Icon::Info => {
            circle(12.0, 12.0, 9.0);
            line(&[(12.0, 11.0), (12.0, 17.0)]);
            dot(12.0, 7.8, 1.1);
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                poly(&[(8.0, 5.0), (19.0, 12.0), (8.0, 19.0)]),
                color,
                Stroke::NONE,
            ));
        }
        Icon::Stop => {
            rect_fill(6.0, 6.0, 18.0, 18.0, 2.2);
        }
        Icon::Lock => {
            rect_stroke(5.0, 10.5, 19.0, 20.5, 2.4, thin);
            let center = p(12.0, 10.5);
            let mut pts = Vec::new();
            for i in 0..=12 {
                let t = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 12.0;
                pts.push(center + Vec2::new(t.cos(), t.sin()) * (4.2 * scale));
            }
            painter.add(Shape::line(pts, thin));
            line(&[(7.8, 10.5), (7.8, 9.0)]);
            line(&[(16.2, 10.5), (16.2, 9.0)]);
            dot(12.0, 15.0, 1.3);
            line(&[(12.0, 15.5), (12.0, 17.5)]);
        }
        Icon::ChevronDown => {
            line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]);
        }
    }
}

pub fn icon_widget(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    draw_icon(ui.painter(), icon, rect, color);
    response
}

pub fn profile_icon(name: &str) -> Icon {
    match name {
        "wheel" => Icon::Wheel,
        "truck" => Icon::Truck,
        "gamepad" => Icon::Gamepad,
        "gauge" => Icon::Gauge,
        "zap" => Icon::Bolt,
        _ => Icon::Flag,
    }
}
