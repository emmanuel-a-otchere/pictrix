// Common utilities shared across all WGSL shaders.

struct Rgb {
    r: f32,
    g: f32,
    b: f32,
}

fn luminance(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn clamp_rgb(rgb: vec3<f32>) -> vec3<f32> {
    return clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn srgb_encode_channel(linear: f32) -> f32 {
    let clamped = clamp(linear, 0.0, 1.0);
    if (clamped <= 0.0031308) {
        return clamped * 12.92;
    }
    return 1.055 * pow(clamped, 1.0 / 2.4) - 0.055;
}

fn srgb_decode_channel(encoded: f32) -> f32 {
    let clamped = clamp(encoded, 0.0, 1.0);
    if (clamped <= 0.04045) {
        return clamped / 12.92;
    }
    return pow((clamped + 0.055) / 1.055, 2.4);
}

fn srgb_encode(rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_encode_channel(rgb.r),
        srgb_encode_channel(rgb.g),
        srgb_encode_channel(rgb.b)
    );
}

fn srgb_decode(rgb: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_decode_channel(rgb.r),
        srgb_decode_channel(rgb.g),
        srgb_decode_channel(rgb.b)
    );
}
