// Focus peaking: edge detection overlay for manual focus assistance.

struct PeakingParams {
    threshold: f32,
    intensity: f32,
    color_r: f32,
    color_g: f32,
    color_b: f32,
}

@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(2) var<uniform> params: PeakingParams;

fn luminance(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.299, 0.587, 0.114));
}

@compute @workgroup_size(8, 8)
fn detect_edges(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(input_texture);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));
    let center = textureLoad(input_texture, coord, 0);
    let center_lum = luminance(center.rgb);

    // Sobel edge detection
    var gx = 0.0;
    var gy = 0.0;

    if (id.x > 0u && id.x < dims.x - 1u && id.y > 0u && id.y < dims.y - 1u) {
        let tl = luminance(textureLoad(input_texture, coord + vec2<i32>(-1, -1), 0).rgb);
        let tc = luminance(textureLoad(input_texture, coord + vec2<i32>(0, -1), 0).rgb);
        let tr = luminance(textureLoad(input_texture, coord + vec2<i32>(1, -1), 0).rgb);
        let ml = luminance(textureLoad(input_texture, coord + vec2<i32>(-1, 0), 0).rgb);
        let mr = luminance(textureLoad(input_texture, coord + vec2<i32>(1, 0), 0).rgb);
        let bl = luminance(textureLoad(input_texture, coord + vec2<i32>(-1, 1), 0).rgb);
        let bc = luminance(textureLoad(input_texture, coord + vec2<i32>(0, 1), 0).rgb);
        let br = luminance(textureLoad(input_texture, coord + vec2<i32>(1, 1), 0).rgb);

        gx = -tl - 2.0 * ml - bl + tr + 2.0 * mr + br;
        gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
    }

    let magnitude = sqrt(gx * gx + gy * gy);
    let is_edge = magnitude > params.threshold;

    var result = center.rgb;
    if (is_edge) {
        let peak_color = vec3<f32>(params.color_r, params.color_g, params.color_b);
        result = mix(center.rgb, peak_color, params.intensity);
    }

    textureStore(output_texture, coord, vec4<f32>(result, center.a));
}
