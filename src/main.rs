// Release builds on Windows are GUI programs: no console window behind the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod app;
mod claude;
mod docs;
mod git;
mod graph;
mod platform;
mod profiles;
mod templates;

use eframe::egui;

const APP_ID: &str = "Kestrel";

/// The app used to be called "AI Git"; move its saved profiles to the new location once.
fn migrate_storage() {
    if let (Some(old), Some(new)) = (eframe::storage_dir("AI Git"), eframe::storage_dir(APP_ID)) {
        if old.is_dir() && !new.exists() {
            let _ = std::fs::rename(old, new);
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kestrel")
            .with_app_id("kestrel") // Linux: matches kestrel.desktop so docks show the icon
            .with_icon(std::sync::Arc::new(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("bundled icon is a valid PNG"),
            ))
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            // macOS: content runs under a hidden titlebar; traffic lights float over the sidebar.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };
    migrate_storage();
    eframe::run_native(APP_ID, opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
