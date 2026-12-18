// Focus stacking: blend frames using saliency-based selection.

struct FocusParams {
    frame_count: u32,
    saliency_threshold: f32,
    padding1: f32,
    padding2: f32,
}

@group(0) @binding(0) var frame0: texture_2d<f32>;
@group(0) @binding(1) var frame1: texture_2d<f32>;
@group(0) @binding(2) var frame2: texture_2d<f32>;
@group(0) @binding(3) var output_texture: texture_storage_2d<rgba32float, write>;
@group(0) @binding(4) var<uniform> params: FocusParams;

fn saliency(tex: texture_2d<f32>, coord: vec2<i32>, dims: vec2<u32>) -> f32 {
    let center = textureLoad(tex, coord, 0).rgb;
    let center_lum = dot(center, vec3<f32>(0.299, 0.587, 0.114));

    var laplacian = 0.0;
    let offsets = array<vec2<i32>, 4>(
        vec2<i32>(-1, 0), vec2<i32>(1, 0),
        vec2<i32>(0, -1), vec2<i32>(0, 1)
    );

    for (var i = 0; i < 4; i++) {
        let nc = coord + offsets[i];
        if (nc.x >= 0 && nc.y >= 0 && nc.x < i32(dims.x) && nc.y < i32(dims.y)) {
            let neighbor = textureLoad(tex, nc, 0).rgb;
            let neighbor_lum = dot(neighbor, vec3<f32>(0.299, 0.587, 0.114));
            laplacian += abs(center_lum - neighbor_lum);
        }
    }

    return laplacian / 4.0;
}

@compute @workgroup_size(8, 8)
fn blend_focus(@builtin(global_invocation_id) id: vec3<u32>) {
    let dims = textureDimensions(frame0);
    if (id.x >= dims.x || id.y >= dims.y) {
        return;
    }

    let coord = vec2<i32>(i32(id.x), i32(id.y));

    let s0 = saliency(frame0, coord, dims);
    let s1 = select(0.0, saliency(frame1, coord, dims), params.frame_count > 1u);
    let s2 = select(0.0, saliency(frame2, coord, dims), params.frame_count > 2u);

    var best_rgb = textureLoad(frame0, coord, 0).rgb;
    var best_s = s0;

    if (s1 > best_s) {
        best_s = s1;
        best_rgb = textureLoad(frame1, coord, 0).rgb;
    }
    if (s2 > best_s) {
        best_s = s2;
        best_rgb = textureLoad(frame2, coord, 0).rgb;
    }

    textureStore(output_texture, coord, vec4<f32>(best_rgb, 1.0));
}
