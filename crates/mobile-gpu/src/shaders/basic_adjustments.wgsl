// Basic image adjustments: exposure, contrast, saturation, white balance.

struct Adjustments {
    exposure: f32,
    contrast: f32,
    saturation: f32,
    temperature: f32,
    tint: f32,
    highlights: f32,
    shadows: f32,
}

@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(2) var<uniform> params: Adjustments;

fn apply_exposure(rgb: vec3<f32>, ev: f32) -> vec3<f32> {
    return rgb * pow(2.0, ev);
}

fn apply_contrast(rgb: vec3<f32>, contrast: f32) -> vec3<f32> {
    let factor = (contrast + 100.0) / 100.0;
    return (rgb - 0.5) * factor + 0.5;
}

fn apply_saturation(rgb: vec3<f32>, saturation: f32) -> vec3<f32> {
    let lum = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let factor = (saturation + 100.0) / 100.0;
    return mix(vec3<f32>(lum), rgb, factor);
}

fn apply_white_balance(rgb: vec3<f32>, temp: f32, tint: f32) -> vec3<f32> {
    // Simplified WB: temperature shifts R/B, tint shifts G/M
    let temp_factor = temp / 100.0;
    let tint_factor = tint / 100.0;
    return rgb * vec3<f32>(
        1.0 + temp_factor * 0.3,
        1.0 - tint_factor * 0.2,
        1.0 - temp_factor * 0.3
    );
}

fn apply_highlights_shadows(rgb: vec3<f32>, highlights: f32, shadows: f32) -> vec3<f32> {
    let lum = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var result = rgb;

    // Highlight recovery: compress values above 0.7
    if (lum > 0.7) {
        let h_factor = 1.0 - (highlights / 100.0) * 0.5;
        result = result * h_factor;
    }

    // Shadow lift: raise values below 0.3
    if (lum < 0.3) {
        let s_factor = 1.0 + (shadows / 100.0) * 0.5;
        result = result * s_factor;
    }

    return result;
}

@compute @workgroup_size(8, 8)
fn apply_basic_adjustments(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(input_texture);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));
    var rgb = textureLoad(input_texture, coord, 0).rgb;

    rgb = apply_exposure(rgb, params.exposure);
    rgb = apply_white_balance(rgb, params.temperature, params.tint);
    rgb = apply_contrast(rgb, params.contrast);
    rgb = apply_saturation(rgb, params.saturation);
    rgb = apply_highlights_shadows(rgb, params.highlights, params.shadows);

    textureStore(output_texture, coord, vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0));
}
