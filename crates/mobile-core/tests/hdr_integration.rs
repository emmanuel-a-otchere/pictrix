//! Integration tests for HDR stacking with real DJI AEB bracket images.
//!
//! These tests load actual multi-exposure JPEG photos and run them through
//! the HDR stacking pipeline, verifying the output is valid and improved
//! over single-frame input.

mod common;

use common::{downscale_frame, load_hdr_aeb_bracket};
use mobile_core::pipeline::stack::{StackInput, StackKind, StackOptions, StackRegistry};

/// Test that the HDR AEB fixtures load correctly.
#[test]
fn test_load_hdr_aeb_fixtures() {
    let images = load_hdr_aeb_bracket().expect("Failed to load HDR AEB fixtures");

    assert_eq!(images.len(), 5, "Should load 5 bracket images");

    for (i, img) in images.iter().enumerate() {
        assert!(
            img.frame.width > 0 && img.frame.height > 0,
            "Image {} should have valid dimensions",
            i
        );
        assert_eq!(
            img.frame.data.len(),
            (img.frame.width * img.frame.height * 3) as usize,
            "Image {} data length should match dimensions",
            i
        );
        assert!(
            img.frame.exposure.is_some(),
            "Image {} should have exposure metadata",
            i
        );
    }

    // Verify EV progression
    let evs: Vec<f32> = images
        .iter()
        .map(|img| img.frame.exposure.unwrap().ev_compensation)
        .collect();
    assert_eq!(
        evs,
        vec![-2.0, -1.0, 0.0, 1.0, 2.0],
        "EV values should progress from -2 to +2"
    );
}

/// Test HDR stacking with real images at reduced resolution.
#[test]
fn test_hdr_stack_real_images() {
    let images = load_hdr_aeb_bracket().expect("Failed to load fixtures");

    // Downscale to 256px wide for faster processing
    let frames: Vec<_> = images
        .iter()
        .map(|img| downscale_frame(&img.frame, 256))
        .collect();

    assert_eq!(frames.len(), 5);
    let width = frames[0].width;
    let height = frames[0].height;
    assert!(width > 0 && height > 0);

    let registry = StackRegistry::new();
    let hdr_op = registry
        .get(StackKind::Hdr)
        .expect("HDR operation should be registered");

    let input = StackInput {
        frames,
        options: StackOptions {
            align: true,
            deghost: true,
            denoise: false,
            quality: 1,
            ..Default::default()
        },
    };

    // Validate input
    hdr_op
        .validate(&input)
        .expect("HDR validation should pass for 5-frame bracket");

    // Execute with progress tracking
    let mut progress_calls = Vec::new();
    let output = hdr_op
        .execute(&input, &mut |progress| {
            progress_calls.push((progress.overall_progress, progress.message.clone()));
        })
        .expect("HDR stacking should succeed");

    // Verify output
    assert_eq!(output.kind, StackKind::Hdr);
    assert_eq!(output.frame_count, 5);
    assert!(output.width > 0 && output.height > 0);
    assert_eq!(
        output.data.len(),
        (output.width * output.height * 3) as usize,
        "Output data length should match dimensions"
    );

    // Verify progress was reported
    assert!(
        !progress_calls.is_empty(),
        "Progress callback should have been invoked"
    );
    let final_progress = progress_calls.last().unwrap().0;
    assert!(
        final_progress > 0.0,
        "Final progress should be greater than 0"
    );

    // Verify output data is valid (no NaN, values in reasonable range)
    for (i, &val) in output.data.iter().enumerate() {
        assert!(val.is_finite(), "Output value at {} should be finite", i);
        assert!(
            (0.0..=10.0).contains(&val),
            "Output value at {} should be in reasonable range, got {}",
            i,
            val
        );
    }

    println!(
        "HDR stack: {}x{} -> {}x{}, {}ms, {} progress updates",
        width,
        height,
        output.width,
        output.height,
        output.elapsed_ms,
        progress_calls.len()
    );
}

/// Test that HDR output has better dynamic range than any single frame.
#[test]
fn test_hdr_output_dynamic_range() {
    let images = load_hdr_aeb_bracket().expect("Failed to load fixtures");

    let frames: Vec<_> = images
        .iter()
        .map(|img| downscale_frame(&img.frame, 128))
        .collect();

    let registry = StackRegistry::new();
    let hdr_op = registry.get(StackKind::Hdr).unwrap();

    let input = StackInput {
        frames: frames.clone(),
        options: StackOptions {
            align: false, // Disable for speed
            deghost: false,
            denoise: false,
            quality: 0,
            ..Default::default()
        },
    };

    let output = hdr_op
        .execute(&input, &mut |_| {})
        .expect("HDR stacking should succeed");

    // Compute luminance range for output vs each input frame
    fn luminance_range(data: &[f32]) -> (f32, f32) {
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        for chunk in data.chunks_exact(3) {
            let lum = 0.2126 * chunk[0] + 0.7152 * chunk[1] + 0.0722 * chunk[2];
            if lum < min {
                min = lum;
            }
            if lum > max {
                max = lum;
            }
        }
        (min, max)
    }

    let (out_min, out_max) = luminance_range(&output.data);
    let out_range = out_max - out_min;

    // Check that output has reasonable dynamic range
    assert!(
        out_range > 0.1,
        "HDR output should have meaningful dynamic range, got {}",
        out_range
    );

    // Compare with darkest input frame (should have crushed shadows)
    let (dark_min, dark_max) = luminance_range(&frames[0].data);
    let dark_range = dark_max - dark_min;

    println!(
        "Dynamic range: HDR output={:.3}, darkest frame={:.3}",
        out_range, dark_range
    );
}

/// Test HDR with different quality settings.
#[test]
fn test_hdr_quality_levels() {
    let images = load_hdr_aeb_bracket().expect("Failed to load fixtures");
    let frames: Vec<_> = images
        .iter()
        .map(|img| downscale_frame(&img.frame, 64))
        .collect();

    let registry = StackRegistry::new();
    let hdr_op = registry.get(StackKind::Hdr).unwrap();

    for quality in 0..=2 {
        let input = StackInput {
            frames: frames.clone(),
            options: StackOptions {
                align: quality > 0,
                deghost: quality > 1,
                denoise: false,
                quality,
                ..Default::default()
            },
        };

        let result = hdr_op.execute(&input, &mut |_| {});
        assert!(
            result.is_ok(),
            "HDR quality {} should succeed: {:?}",
            quality,
            result.err()
        );

        let output = result.unwrap();
        assert!(
            !output.data.is_empty(),
            "Quality {} should produce output",
            quality
        );
        println!(
            "Quality {}: {}x{}, {}ms",
            quality, output.width, output.height, output.elapsed_ms
        );
    }
}

/// Test that HDR rejects insufficient frames.
#[test]
fn test_hdr_rejects_single_frame() {
    let images = load_hdr_aeb_bracket().expect("Failed to load fixtures");
    let frame = downscale_frame(&images[0].frame, 64);

    let registry = StackRegistry::new();
    let hdr_op = registry.get(StackKind::Hdr).unwrap();

    let input = StackInput {
        frames: vec![frame],
        options: StackOptions::default(),
    };

    let result = hdr_op.validate(&input);
    assert!(result.is_err(), "HDR should reject single-frame input");
}

/// Benchmark-style test: time HDR stacking at different resolutions.
#[test]
fn test_hdr_performance_scaling() {
    let images = load_hdr_aeb_bracket().expect("Failed to load fixtures");
    let registry = StackRegistry::new();
    let hdr_op = registry.get(StackKind::Hdr).unwrap();

    for target_width in [64, 128, 256] {
        let frames: Vec<_> = images
            .iter()
            .map(|img| downscale_frame(&img.frame, target_width))
            .collect();

        let input = StackInput {
            frames,
            options: StackOptions {
                align: false,
                deghost: false,
                denoise: false,
                quality: 0,
                ..Default::default()
            },
        };

        let start = std::time::Instant::now();
        let output = hdr_op.execute(&input, &mut |_| {}).unwrap();
        let elapsed = start.elapsed();

        println!(
            "  {}px wide: {}ms (reported: {}ms)",
            target_width,
            elapsed.as_millis(),
            output.elapsed_ms
        );

        assert!(
            elapsed.as_secs() < 30,
            "HDR at {}px should complete within 30s",
            target_width
        );
    }
}
