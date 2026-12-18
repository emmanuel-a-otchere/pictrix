// Panorama blending: feather blend overlapping frames on a wide canvas.

struct PanoParams {
    frame_count: u32,
    output_width: u32,
    output_height: u32,
    feather_width: f32,
}

@group(0) @binding(0) var frame0: texture_2d<f32>;
@group(0) @binding(1) var frame1: texture_2d<f32>;
@group(0) @binding(2) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(3) var<uniform> params: PanoParams;
@group(0) @binding(4) var<storage, read> frame_offsets: array<i32>;

fn feather_weight(x_in_frame: f32, frame_width: f32, feather: f32) -> f32 {
    let edge_dist = min(x_in_frame, frame_width - 1.0 - x_in_frame);
    return clamp(edge_dist / feather, 0.0, 1.0);
}

@compute @workgroup_size(8, 8)
fn blend_panorama(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.output_width || id.y >= params.output_height) {
        return;
    }

    let out_coord = vec2<i32>(i32(id.x), i32(id.y));
    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;

    let frame_dims = textureDimensions(frame0);
    let fw = f32(frame_dims.x);
    let fh = f32(frame_dims.y);

    // Check frame 0
    let offset0 = frame_offsets[0];
    let fx0 = i32(id.x) - offset0;
    if (fx0 >= 0 && fx0 < i32(frame_dims.x) && id.y < frame_dims.y) {
        let rgb = textureLoad(frame0, vec2<i32>(fx0, i32(id.y)), 0).rgb;
        let w = feather_weight(f32(fx0), fw, params.feather_width);
        sum += rgb * w;
        weight_sum += w;
    }

    // Check frame 1
    if (params.frame_count > 1u) {
        let offset1 = frame_offsets[1];
        let fx1 = i32(id.x) - offset1;
        if (fx1 >= 0 && fx1 < i32(frame_dims.x) && id.y < frame_dims.y) {
            let rgb = textureLoad(frame1, vec2<i32>(fx1, i32(id.y)), 0).rgb;
            let w = feather_weight(f32(fx1), fw, params.feather_width);
            sum += rgb * w;
            weight_sum += w;
        }
    }

    var result = vec3<f32>(0.0);
    if (weight_sum > 1e-10) {
        result = sum / weight_sum;
    }

    textureStore(output_texture, out_coord, vec4<f32>(result, 1.0));
}
