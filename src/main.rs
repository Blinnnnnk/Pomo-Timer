#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod artwork;
mod models;
mod platform;
mod sound;
mod storage;
mod timer_engine;
mod tray;
mod ui_day_tab;
mod ui_history_tab;
mod ui_settings_tab;
mod ui_theme;
mod ui_timer_tab;

use app::{PomoApp, PANEL_HEIGHT, PANEL_WIDTH};

fn load_window_icon() -> Option<egui::IconData> {
    let pm = artwork::render_app_icon_pixmap(128);
    let rgba = artwork::pixmap_to_unpremul_rgba(&pm);
    Some(egui::IconData {
        rgba,
        width: pm.width(),
        height: pm.height(),
    })
}

fn main() -> eframe::Result<()> {
    // Allow build tooling to export our flagship vector icon cleanly
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--export-icon-png" {
        let pm = artwork::render_app_icon_pixmap(512);
        let _ = pm.save_png(&args[2]);
        return Ok(());
    }

    let (_wl, _wt, work_r, work_b) = platform::primary_work_area();
    let start_x = (work_r as f32 - PANEL_WIDTH - 28.0).max(24.0);
    let start_y = (work_b as f32 - PANEL_HEIGHT - 56.0).max(24.0);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Pomo Timer")
        .with_inner_size([PANEL_WIDTH, PANEL_HEIGHT])
        .with_min_inner_size([PANEL_WIDTH, PANEL_HEIGHT])
        .with_max_inner_size([PANEL_WIDTH, PANEL_HEIGHT])
        .with_position([start_x, start_y])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(false);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "Pomo Timer",
        options,
        Box::new(|cc| Ok(Box::new(PomoApp::new(cc)))),
    )
}
