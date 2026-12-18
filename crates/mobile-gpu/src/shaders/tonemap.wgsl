// Sigmoid tone mapping for HDR to display range conversion.

struct TonemapParams {
    middle_grey: f32,
    contrast: f32,
    highlight_rolloff: f32,
    shadow_lift: f32,
}

@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(2) var<uniform> params: TonemapParams;

fn sigmoid(x: f32, contrast: f32) -> f32 {
    return 1.0 / (1.0 + exp(-contrast * (x - 1.0)));
}

fn tonemap_channel(x: f32, params: TonemapParams) -> f32 {
    let normalized = max(x, 0.0) / params.middle_grey;
    let sig = sigmoid(normalized, max(params.contrast, 0.01));
    let linear_part = min(normalized * 0.5, 1.0);
    let blend = min(params.contrast / 3.0, 1.0);

    var result = linear_part * (1.0 - blend) + sig * blend;

    // Highlight rolloff
    if (result > 0.8 && params.highlight_rolloff > 0.0) {
        let over = result - 0.8;
        result = 0.8 + over * (1.0 - params.highlight_rolloff * over * 2.0);
    }

    // Shadow lift
    if (params.shadow_lift > 0.0 && result < 0.2) {
        result = result + params.shadow_lift * (0.2 - result) * 0.5;
    }

    return clamp(result, 0.0, 1.0);
}

@compute @workgroup_size(8, 8)
fn apply_tonemap(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(input_texture);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));
    let rgb = textureLoad(input_texture, coord, 0).rgb;

    let mapped = vec3<f32>(
        tonemap_channel(rgb.r, params),
        tonemap_channel(rgb.g, params),
        tonemap_channel(rgb.b, params)
    );

    textureStore(output_texture, coord, vec4<f32>(mapped, 1.0));
}
