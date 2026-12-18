// Histogram computation: 256-bin luminance and RGB histograms.

struct HistogramParams {
    width: u32,
    height: u32,
    padding1: u32,
    padding2: u32,
}

@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> histogram_lum: array<atomic<u32>>;
@group(0) @binding(2) var<storage, read_write> histogram_r: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> histogram_g: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> histogram_b: array<atomic<u32>>;
@group(0) @binding(5) var<uniform> params: HistogramParams;

fn luminance(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@compute @workgroup_size(8, 8)
fn compute_histogram(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.width || id.y >= params.height) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));
    let rgb = textureLoad(input_texture, coord, 0).rgb;

    // Convert to 0-255 bin indices
    let r_bin = u32(clamp(rgb.r, 0.0, 1.0) * 255.0);
    let g_bin = u32(clamp(rgb.g, 0.0, 1.0) * 255.0);
    let b_bin = u32(clamp(rgb.b, 0.0, 1.0) * 255.0);
    let lum_bin = u32(clamp(luminance(rgb), 0.0, 1.0) * 255.0);

    atomicAdd(&histogram_r[r_bin], 1u);
    atomicAdd(&histogram_g[g_bin], 1u);
    atomicAdd(&histogram_b[b_bin], 1u);
    atomicAdd(&histogram_lum[lum_bin], 1u);
}
