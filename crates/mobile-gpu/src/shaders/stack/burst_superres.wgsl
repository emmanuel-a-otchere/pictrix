// Burst super-resolution: shift-and-add reconstruction on high-res grid.

struct BurstParams {
    frame_count: u32,
    scale_factor: f32,
    input_width: u32,
    input_height: u32,
}

@group(0) @binding(0) var frame0: texture_2d<f32>;
@group(0) @binding(1) var frame1: texture_2d<f32>;
@group(0) @binding(2) var frame2: texture_2d<f32>;
@group(0) @binding(3) var frame3: texture_2d<f32>;
@group(0) @binding(4) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(5) var<uniform> params: BurstParams;
@group(0) @binding(6) var<storage, read> shifts: array<vec2<f32>>;

@compute @workgroup_size(8, 8)
fn superres_burst(@builtin(global_invocation_id) id: vec3<u32>) {
    let out_dims = textureDimensions(output_texture);
    if (id.x >= out_dims.x || id.y >= out_dims.y) {
        return;
    }

    let out_coord = vec2<i32>(i32(id.x), i32(id.y));
    var sum = vec3<f32>(0.0);
    var weight_sum = 0.0;

    let in_dims = vec2<u32>(params.input_width, params.input_height);

    // For each input frame, splat its contribution to this output pixel
    for (var f = 0u; f < params.frame_count; f++) {
        let shift = shifts[f];

        // Map output pixel back to input coordinates
        let in_x = (f32(id.x) + 0.5) / params.scale_factor + shift.x;
        let in_y = (f32(id.y) + 0.5) / params.scale_factor + shift.y;

        if (in_x >= 0.0 && in_y >= 0.0 && in_x < f32(in_dims.x) && in_y < f32(in_dims.y)) {
            let ix = i32(in_x);
            let iy = i32(in_y);
            let fx = in_x - f32(ix);
            let fy = in_y - f32(iy);

            var rgb = vec3<f32>(0.0);
            if (f == 0u) {
                rgb = bilinear_sample(frame0, ix, iy, fx, fy, in_dims);
            } else if (f == 1u) {
                rgb = bilinear_sample(frame1, ix, iy, fx, fy, in_dims);
            } else if (f == 2u) {
                rgb = bilinear_sample(frame2, ix, iy, fx, fy, in_dims);
            } else {
                rgb = bilinear_sample(frame3, ix, iy, fx, fy, in_dims);
            }

            sum += rgb;
            weight_sum += 1.0;
        }
    }

    var result = vec3<f32>(0.0);
    if (weight_sum > 0.0) {
        result = sum / weight_sum;
    }

    textureStore(output_texture, out_coord, vec4<f32>(result, 1.0));
}

fn bilinear_sample(
    tex: texture_2d<f32>,
    x: i32,
    y: i32,
    fx: f32,
    fy: f32,
    dims: vec2<u32>
) -> vec3<f32> {
    let x0 = clamp(x, 0, i32(dims.x) - 1);
    let y0 = clamp(y, 0, i32(dims.y) - 1);
    let x1 = clamp(x + 1, 0, i32(dims.x) - 1);
    let y1 = clamp(y + 1, 0, i32(dims.y) - 1);

    let v00 = textureLoad(tex, vec2<i32>(x0, y0), 0).rgb;
    let v01 = textureLoad(tex, vec2<i32>(x1, y0), 0).rgb;
    let v10 = textureLoad(tex, vec2<i32>(x0, y1), 0).rgb;
    let v11 = textureLoad(tex, vec2<i32>(x1, y1), 0).rgb;

    return v00 * (1.0 - fx) * (1.0 - fy)
        + v01 * fx * (1.0 - fy)
        + v10 * (1.0 - fx) * fy
        + v11 * fx * fy;
}
