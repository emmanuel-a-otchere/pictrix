//! Pictrix — Desktop development shell.
//!
//! Runs the full mobile UI stack on desktop using the stub platform.
//! This allows developing and testing the entire app without a mobile device.
//!
//! Usage:
//!   cargo run -p pictrix-desktop

use design_tokens::{themes, SharedTokenProvider};
use eframe::egui;
use mobile_ffi::ActivePlatform;
use mobile_ui::MobileApp;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    env_logger::init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([480.0, 900.0]) // Phone-like aspect ratio
            .with_min_inner_size([360.0, 640.0])
            .with_title("Pictrix — Desktop Dev"),
        ..Default::default()
    };

    eframe::run_native(
        "Pictrix",
        options,
        Box::new(|_cc| {
            // Create the stub platform for desktop
            let platform = Arc::new(ActivePlatform::default());

            // Create the token provider with the default theme
            let tokens = Arc::new(SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone()))
                as Arc<dyn design_tokens::TokenProvider>;

            // Create the mobile app
            let app = MobileApp::new(platform, tokens);

            Ok(Box::new(DesktopApp { app }))
        }),
    )
}

struct DesktopApp {
    app: MobileApp,
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.render(ctx);
    }
}
