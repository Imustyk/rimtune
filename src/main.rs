//! RimTune: native control center for Thrustmaster racing wheels.
//!
//! Copyright (C) 2026 Igor Musteata and contributors.
//!
//! RimTune is free software: you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the Free
//! Software Foundation, either version 3 of the License, or (at your option)
//! any later version. It is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General
//! Public License for more details: <https://www.gnu.org/licenses/gpl-3.0.html>

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod dinput;
mod hardware;
mod icons;
mod model;
mod theme;
mod tray;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    if std::env::args().skip(1).any(|arg| arg == "--probe") {
        // In a GUI-subsystem release build stdout is detached; attach to the
        // parent console so `--probe` still prints its report when launched
        // from a terminal. Debug builds already use the console subsystem.
        #[cfg(target_os = "windows")]
        attach_parent_console();
        let code = hardware::run_probe();
        std::process::exit(code);
    }

    if std::env::args().skip(1).any(|arg| arg == "--help" || arg == "-h") {
        #[cfg(target_os = "windows")]
        attach_parent_console();
        println!("RimTune {}", env!("CARGO_PKG_VERSION"));
        println!("Usage: rimtune [--probe] [--help]");
        println!("  --probe   Open the connected wheel over USB, read input reports and");
        println!("            exercise range/gain/auto-center/force-test writes, then");
        println!("            restore 900 deg, gain 100% and auto-center 100%.");
        println!("  --help    Show this message.");
        return Ok(());
    }

    // A second copy would fight the first one over the wheel.
    if tray::show_running_instance() {
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RimTune")
            .with_app_id("rimtune")
            .with_inner_size([1320.0, 860.0])
            .with_min_inner_size([1020.0, 680.0])
            .with_icon(app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        "RimTune",
        options,
        Box::new(|cc| Ok(Box::new(app::HubApp::new(cc)))),
    )
}

#[cfg(target_os = "windows")]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Procedurally painted window icon (dark badge, accent ring and spokes).
pub fn app_icon() -> egui::IconData {
    const SIZE: usize = 64;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let c = (SIZE as f32 - 1.0) / 2.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let r = (dx * dx + dy * dy).sqrt();
            let alpha = ((31.0 - r) / 1.6).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let mut col = [13.0f32, 20.0, 29.0];
            if (r - 27.5).abs() < 2.2 {
                col = [26.0, 168.0, 255.0];
            }
            if r < 10.5 {
                col = [26.0, 168.0, 255.0];
            }
            if r < 6.0 {
                col = [8.0, 14.0, 22.0];
            }
            for k in 0..3 {
                let ang = -std::f32::consts::FRAC_PI_2
                    + k as f32 * (std::f32::consts::TAU / 3.0);
                let (ux, uy) = (ang.cos(), ang.sin());
                let along = dx * ux + dy * uy;
                let perp = (dx * uy - dy * ux).abs();
                if along > 7.0 && along < 25.5 && perp < 2.3 {
                    col = [168.0, 220.0, 255.0];
                }
            }
            let idx = (y * SIZE + x) * 4;
            rgba[idx] = col[0] as u8;
            rgba[idx + 1] = col[1] as u8;
            rgba[idx + 2] = col[2] as u8;
            rgba[idx + 3] = (alpha * 255.0) as u8;
        }
    }
    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}
