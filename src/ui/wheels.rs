//! Supported wheels: what the app can do with each Thrustmaster model.

use super::widgets;
use super::{card_head, hint_text};
use crate::app::HubApp;
use crate::icons::Icon;
use crate::theme::{self, Palette};
use eframe::egui::{Align, Label, Layout, RichText, Ui};

/// (wheel, USB product IDs that identify it, what to know)
type Row = (&'static str, &'static [u16], &'static str);

const CONTROLLED: [Row; 5] = [
    (
        "T300 RS, T300 RS GT, T300 Ferrari",
        &[0xb66e, 0xb66f, 0xb66d],
        "Up to 1080\u{00b0}. Set the base switch to PC / PS3. A T-GT II can also appear as a T300.",
    ),
    ("T248 and T128", &[0xb696], "Up to 900\u{00b0}. The T248 screen is not controlled."),
    ("TX", &[0xb669], "Up to 900\u{00b0}."),
    (
        "TS-XW",
        &[0xb692],
        "Up to 1080\u{00b0}. The Xbox T598 also appears as a TS-XW in its Legacy mode.",
    ),
    ("TS-PC Racer", &[0xb689], "Up to 1080\u{00b0}."),
];

const NOT_CONTROLLED: [(&str, &str); 5] = [
    ("T598 (native mode)", "Direct drive. No documented protocol found."),
    ("T818", "Direct drive. No documented protocol found."),
    ("T-GT III", "Uses the T598 base. No documented protocol found."),
    ("T150, TMX and T500 RS", "Use a different protocol that this app does not implement."),
    ("T80 and Ferrari 458 Spider", "No force feedback motor to configure."),
];

impl HubApp {
    pub fn wheels_ui(&mut self, ui: &mut Ui, pal: Palette) {
        ui.label(
            RichText::new("Supported wheels")
                .font(theme::bold(28.0))
                .color(theme::TEXT),
        );
        ui.add(
            Label::new(
                RichText::new(
                    "Plug in a wheel and the app picks the right model, rotation limit and button layout by itself.",
                )
                .font(theme::regular(13.5))
                .color(theme::MUTED),
            )
            .wrap(),
        );
        ui.add_space(14.0);

        let connected = self
            .snapshot
            .connection
            .details()
            .map(|info| info.product_id);

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Full control",
                "Rotation, force strength, auto-center, spring, damper, force tests and live input.",
                |_| {},
            );
            for (name, pids, note) in CONTROLLED {
                widgets::divider(ui);
                let here = connected.is_some_and(|pid| pids.contains(&pid));
                row(ui, name, note, |ui| {
                    if here {
                        widgets::pill_with_dot(
                            ui,
                            "Connected",
                            theme::SUCCESS,
                            theme::alpha(theme::SUCCESS, 30),
                            theme::SUCCESS,
                        );
                    }
                });
            }
            ui.add_space(10.0);
            widgets::notice(
                ui,
                Icon::Info,
                "Development uses a T300 RS. The other wheels follow the same documented protocol but have not been tested with this app, so start with low force.",
                theme::TEXT_2,
                pal.accent,
            );
        });
        ui.add_space(16.0);

        widgets::card(ui, |ui| {
            card_head(
                ui,
                "Not controlled yet",
                "The app never sends commands to these wheels. Use Thrustmaster's own software for them.",
                |_| {},
            );
            for (name, note) in NOT_CONTROLLED {
                widgets::divider(ui);
                row(ui, name, note, |_| {});
            }
        });
        ui.add_space(10.0);
        hint_text(
            ui,
            "Own one of these? Open an issue on GitHub with the text from Settings > Copy device info.",
        );
    }
}

fn row(ui: &mut Ui, name: &str, note: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 120.0).max(160.0);
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.label(RichText::new(name).font(theme::semibold(13.5)).color(theme::TEXT));
            ui.add_space(-3.0);
            ui.add(
                Label::new(RichText::new(note).font(theme::regular(12.5)).color(theme::MUTED))
                    .wrap(),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
}
