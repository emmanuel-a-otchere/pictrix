// HDR merge: combine exposure bracket frames with weighted averaging.

struct HdrParams {
    frame_count: u32,
    reference_idx: u32,
    deghost_enabled: u32,
    padding: u32,
}

@group(0) @binding(0) var frame0: texture_2d<f32>;
@group(0) @binding(1) var frame1: texture_2d<f32>;
@group(0) @binding(2) var frame2: texture_2d<f32>;
@group(0) @binding(3) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(4) var<uniform> params: HdrParams;
@group(0) @binding(5) var<storage, read> exposure_scales: array<f32>;

fn saturation_weight(value: f32) -> f32 {
    // Smooth falloff near saturation (1.0)
    if (value > 0.95) {
        return max(0.0, (1.0 - value) * 20.0);
    }
    return 1.0;
}

fn merge_pixel(coord: vec2<i32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;

    // Frame 0
    let rgb0 = textureLoad(frame0, coord, 0).rgb;
    let scale0 = exposure_scales[0];
    let norm0 = rgb0 / scale0;
    let w0 = saturation_weight(max(norm0.r, max(norm0.g, norm0.b))) / scale0;
    sum += norm0 * w0;
    weight_sum += w0;

    // Frame 1
    if (params.frame_count > 1u) {
        let rgb1 = textureLoad(frame1, coord, 0).rgb;
        let scale1 = exposure_scales[1];
        let norm1 = rgb1 / scale1;
        let w1 = saturation_weight(max(norm1.r, max(norm1.g, norm1.b))) / scale1;
        sum += norm1 * w1;
        weight_sum += w1;
    }

    // Frame 2
    if (params.frame_count > 2u) {
        let rgb2 = textureLoad(frame2, coord, 0).rgb;
        let scale2 = exposure_scales[2];
        let norm2 = rgb2 / scale2;
        let w2 = saturation_weight(max(norm2.r, max(norm2.g, norm2.b))) / scale2;
        sum += norm2 * w2;
        weight_sum += w2;
    }

    if (weight_sum > 1e-10) {
        return sum / weight_sum;
    }
    return vec3<f32>(0.0);
}

@compute @workgroup_size(8, 8)
fn merge_hdr(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(frame0);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));
    let merged = merge_pixel(coord);

    textureStore(output_texture, coord, vec4<f32>(merged, 1.0));
}
