// Night mode: temporal stacking with sigma-clipped mean for noise reduction.

struct NightParams {
    frame_count: u32,
    star_suppression: u32,
    noise_reduction: f32,
    sigma_threshold: f32,
}

@group(0) @binding(0) var frame0: texture_2d<f32>;
@group(0) @binding(1) var frame1: texture_2d<f32>;
@group(0) @binding(2) var frame2: texture_2d<f32>;
@group(0) @binding(3) var frame3: texture_2d<f32>;
@group(0) @binding(4) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(5) var<uniform> params: NightParams;

fn sigma_clipped_mean(values: array<f32, 4>, count: u32, sigma: f32) -> f32 {
    if (count == 0u) {
        return 0.0;
    }

    // Compute mean
    var mean = 0.0;
    for (var i = 0u; i < count; i++) {
        mean += values[i];
    }
    mean /= f32(count);

    // Compute std dev
    var variance = 0.0;
    for (var i = 0u; i < count; i++) {
        let diff = values[i] - mean;
        variance += diff * diff;
    }
    let std_dev = sqrt(variance / f32(count));

    // Sigma clip and recompute
    if (params.star_suppression == 1u && std_dev > 0.001) {
        var clipped_sum = 0.0;
        var clipped_count = 0u;
        let threshold = sigma * std_dev;
        for (var i = 0u; i < count; i++) {
            if (abs(values[i] - mean) <= threshold) {
                clipped_sum += values[i];
                clipped_count += 1u;
            }
        }
        if (clipped_count > 0u) {
            return clipped_sum / f32(clipped_count);
        }
    }

    return mean;
}

@compute @workgroup_size(8, 8)
fn stack_night(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(frame0);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));
    var result = vec3<f32>(0.0);

    for (var c = 0; c < 3; c++) {
        var values: array<f32, 4>;
        values[0] = textureLoad(frame0, coord, 0)[c];
        values[1] = select(0.0, textureLoad(frame1, coord, 0)[c], params.frame_count > 1u);
        values[2] = select(0.0, textureLoad(frame2, coord, 0)[c], params.frame_count > 2u);
        values[3] = select(0.0, textureLoad(frame3, coord, 0)[c], params.frame_count > 3u);

        result[c] = sigma_clipped_mean(values, params.frame_count, params.sigma_threshold);
    }

    textureStore(output_texture, coord, vec4<f32>(result, 1.0));
}
