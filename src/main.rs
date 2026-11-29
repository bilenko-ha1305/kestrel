mod api;
mod app;
mod claude;
mod git;
mod graph;
mod profiles;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AI Git")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 600.0])
            // macOS: content runs under a hidden titlebar; traffic lights float over the sidebar.
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };
    eframe::run_native("AI Git", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
