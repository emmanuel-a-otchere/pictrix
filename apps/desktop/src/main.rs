//! Pictrix — Desktop development shell.
//!
//! Runs the full mobile UI stack on desktop using the stub platform.
//! This allows developing and testing the entire app without a mobile device.
//!
//! Usage:
//!   cargo run -p pictrix-desktop              # Normal launch
//!   cargo run -p pictrix-desktop -- --seed-hdr  # Launch with HDR test images pre-loaded

use design_tokens::{themes, SharedTokenProvider};
use eframe::egui;
use mobile_app::platform::FrameMetadata;
use mobile_app::state::LibraryPhoto;
use mobile_ffi::ActivePlatform;
use mobile_ui::MobileApp;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    env_logger::init();

    let args: Vec<String> = std::env::args().collect();
    let seed_hdr = args.iter().any(|a| a == "--seed-hdr");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([480.0, 900.0])
            .with_min_inner_size([360.0, 640.0])
            .with_title("Pictrix — Desktop Dev"),
        ..Default::default()
    };

    eframe::run_native(
        "Pictrix",
        options,
        Box::new(move |_cc| {
            let platform = Arc::new(ActivePlatform::default());
            let tokens = Arc::new(SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone()))
                as Arc<dyn design_tokens::TokenProvider>;

            let mut app = MobileApp::new(platform, tokens);

            if seed_hdr {
                seed_hdr_images(&mut app);
            }

            Ok(Box::new(DesktopApp { app }))
        }),
    )
}

/// Seed the library with the HDR AEB test images.
///
/// Copies fixture images to the app's data directory and registers them
/// as library photos with real file paths so the merge pipeline can
/// decode and process actual image data.
fn seed_hdr_images(app: &mut MobileApp) {
    let fixtures_dir = find_fixtures_dir();
    let Some(fixtures_dir) = fixtures_dir else {
        log::warn!("HDR fixtures not found, skipping seed");
        return;
    };

    let data_dir = std::env::temp_dir().join("pictrix_seed");
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        log::error!("Failed to create seed dir: {}", e);
        return;
    }

    // DJI AEB 5-frame bracket: EV -2, -1, 0, +1, +2
    let ev_values = [-2.0f32, -1.0, 0.0, 1.0, 2.0];

    let mut entries: Vec<_> = match std::fs::read_dir(&fixtures_dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
        Err(e) => {
            log::error!("Failed to read fixtures dir: {}", e);
            return;
        }
    };
    entries.sort_by_key(|e| e.file_name());

    let jpeg_entries: Vec<_> = entries
        .iter()
        .filter(|e| {
            e.path()
                .extension()
                .map(|ext| ext == "jpg" || ext == "jpeg")
                .unwrap_or(false)
        })
        .collect();

    for (i, entry) in jpeg_entries.iter().enumerate() {
        let src = entry.path();
        let filename = format!("hdr_frame_{}.jpg", i);
        let dest = data_dir.join(&filename);

        if let Err(e) = std::fs::copy(&src, &dest) {
            log::warn!("Failed to copy {}: {}", src.display(), e);
            continue;
        }

        // Get image dimensions
        let (width, height, size_bytes) = match image::open(&dest) {
            Ok(img) => {
                use image::GenericImageView;
                let (w, h) = img.dimensions();
                let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                (w, h, size)
            }
            Err(_) => (1024, 768, 0),
        };

        let ev = ev_values.get(i).copied().unwrap_or(0.0);
        let photo = LibraryPhoto {
            id: format!("hdr-seed-{}", i),
            name: format!("HDR {:+.0}EV.jpg", ev),
            path: dest.display().to_string(),
            width,
            height,
            format: "jpeg".to_string(),
            size_bytes,
            timestamp_ms: 1797059137611 + (i as u64) * 1000,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: Some(FrameMetadata {
                shutter_seconds: 1.0 / 125.0 * 2f32.powf(ev),
                iso: 100.0,
                aperture: 1.8,
                ev_compensation: ev,
                timestamp_ms: 1797059137611 + (i as u64) * 1000,
                ..FrameMetadata::default()
            }),
        };

        app.state.library.add_photo(photo);
        log::info!(
            "Seeded HDR frame {}: {} ({}x{})",
            i,
            filename,
            width,
            height
        );
    }

    // Pre-select all seeded frames and set detected kind to HDR
    let ids: Vec<String> = (0..jpeg_entries.len())
        .map(|i| format!("hdr-seed-{}", i))
        .collect();
    app.state.merge.pending_frames = ids;
    app.state.merge.detected_kind = Some(mobile_core::pipeline::stack::StackKind::Hdr);

    log::info!("Seeded {} HDR bracket images", jpeg_entries.len());
}

/// Find the HDR fixtures directory.
///
/// Searches relative to the executable and the workspace root.
fn find_fixtures_dir() -> Option<PathBuf> {
    let candidates = [
        // Relative to workspace root (when running via cargo)
        PathBuf::from("crates/mobile-core/tests/fixtures/hdr_aeb"),
        // Relative to the crate directory
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/mobile-core/tests/fixtures/hdr_aeb"),
        // Absolute workspace path
        PathBuf::from("/workspace/Pictrix/crates/mobile-core/tests/fixtures/hdr_aeb"),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return Some(candidate.clone());
        }
    }
    None
}

struct DesktopApp {
    app: MobileApp,
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.render(ctx);
    }
}
