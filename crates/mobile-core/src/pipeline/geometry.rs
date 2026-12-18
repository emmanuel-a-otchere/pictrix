//! Geometry transformations — crop, rotate, flip, perspective.
//!
//! Ported (simplified) from CalibRaw's `pipeline/geometry.rs`.

use serde::{Deserialize, Serialize};

/// A crop rectangle in normalized coordinates (0.0 - 1.0).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl CropRect {
    pub const fn full_frame() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }

    pub fn is_full_frame(&self) -> bool {
        (self.x).abs() < 1e-6
            && (self.y).abs() < 1e-6
            && (self.width - 1.0).abs() < 1e-6
            && (self.height - 1.0).abs() < 1e-6
    }

    pub fn sanitize(&mut self) {
        self.x = self.x.clamp(0.0, 0.99);
        self.y = self.y.clamp(0.0, 0.99);
        self.width = self.width.clamp(0.01, 1.0 - self.x);
        self.height = self.height.clamp(0.01, 1.0 - self.y);
    }

    /// Convert to pixel coordinates.
    pub fn to_pixels(&self, img_width: u32, img_height: u32) -> (u32, u32, u32, u32) {
        let x = (self.x * img_width as f32) as u32;
        let y = (self.y * img_height as f32) as u32;
        let w = (self.width * img_width as f32) as u32;
        let h = (self.height * img_height as f32) as u32;
        (x, y, w.min(img_width - x), h.min(img_height - y))
    }
}

impl Default for CropRect {
    fn default() -> Self {
        Self::full_frame()
    }
}

/// Rotation angle in degrees (0, 90, 180, 270 for right-angle; arbitrary for fine).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rotation {
    /// Rotation in degrees, counter-clockwise.
    pub degrees: f32,
}

impl Rotation {
    pub const fn none() -> Self {
        Self { degrees: 0.0 }
    }

    pub fn is_none(&self) -> bool {
        self.degrees.abs() < 1e-6
    }

    pub fn sanitize(&mut self) {
        // Normalize to [-180, 180]
        while self.degrees > 180.0 {
            self.degrees -= 360.0;
        }
        while self.degrees < -180.0 {
            self.degrees += 360.0;
        }
    }

    /// Whether this is a right-angle rotation (90/180/270).
    pub fn is_right_angle(&self) -> bool {
        let d = self.degrees.abs() % 360.0;
        (d - 90.0).abs() < 1e-6 || (d - 180.0).abs() < 1e-6 || (d - 270.0).abs() < 1e-6
    }
}

/// Horizontal/vertical flip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flip {
    pub horizontal: bool,
    pub vertical: bool,
}

impl Flip {
    pub const fn none() -> Self {
        Self {
            horizontal: false,
            vertical: false,
        }
    }

    pub fn is_none(&self) -> bool {
        !self.horizontal && !self.vertical
    }
}

/// Complete geometry transform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GeometryTransform {
    pub crop: CropRect,
    pub rotation: Rotation,
    pub flip: Flip,
    /// Aspect ratio lock (width/height, 0.0 = free).
    pub aspect_ratio: f32,
}

impl GeometryTransform {
    pub const fn identity() -> Self {
        Self {
            crop: CropRect::full_frame(),
            rotation: Rotation::none(),
            flip: Flip::none(),
            aspect_ratio: 0.0,
        }
    }

    pub fn is_identity(&self) -> bool {
        self.crop.is_full_frame() && self.rotation.is_none() && self.flip.is_none()
    }

    pub fn sanitize(&mut self) {
        self.crop.sanitize();
        self.rotation.sanitize();
    }

    /// Compute the output dimensions after applying this transform.
    pub fn output_dimensions(&self, input_width: u32, input_height: u32) -> (u32, u32) {
        let (_, _, crop_w, crop_h) = self.crop.to_pixels(input_width, input_height);

        if self.rotation.is_right_angle() {
            let degrees = self.rotation.degrees.abs() as i32 % 360;
            if degrees == 90 || degrees == 270 {
                (crop_h, crop_w)
            } else {
                (crop_w, crop_h)
            }
        } else {
            // Arbitrary rotation: compute bounding box
            let rad = self.rotation.degrees.to_radians();
            let cos = rad.cos().abs();
            let sin = rad.sin().abs();
            let w = crop_w as f32 * cos + crop_h as f32 * sin;
            let h = crop_w as f32 * sin + crop_h as f32 * cos;
            (w as u32, h as u32)
        }
    }
}

/// Apply a geometry transform to an RGB f32 image.
/// Returns the transformed image and its new dimensions.
pub fn apply_geometry(
    data: &[f32],
    width: u32,
    height: u32,
    transform: &GeometryTransform,
) -> (Vec<f32>, u32, u32) {
    if transform.is_identity() {
        return (data.to_vec(), width, height);
    }

    let w = width as usize;

    // Step 1: Crop
    let (cx, cy, cw, ch) = transform.crop.to_pixels(width, height);
    let cw = cw as usize;
    let ch = ch as usize;
    let cx = cx as usize;
    let cy = cy as usize;

    let mut cropped = vec![0.0f32; cw * ch * 3];
    for y in 0..ch {
        for x in 0..cw {
            let src = ((cy + y) * w + (cx + x)) * 3;
            let dst = (y * cw + x) * 3;
            cropped[dst] = data[src];
            cropped[dst + 1] = data[src + 1];
            cropped[dst + 2] = data[src + 2];
        }
    }

    // Step 2: Flip
    let mut flipped = cropped;
    if !transform.flip.is_none() {
        let mut temp = vec![0.0f32; cw * ch * 3];
        for y in 0..ch {
            for x in 0..cw {
                let src_x = if transform.flip.horizontal {
                    cw - 1 - x
                } else {
                    x
                };
                let src_y = if transform.flip.vertical {
                    ch - 1 - y
                } else {
                    y
                };
                let src = (src_y * cw + src_x) * 3;
                let dst = (y * cw + x) * 3;
                temp[dst] = flipped[src];
                temp[dst + 1] = flipped[src + 1];
                temp[dst + 2] = flipped[src + 2];
            }
        }
        flipped = temp;
    }

    // Step 3: Rotate
    if transform.rotation.is_none() {
        return (flipped, cw as u32, ch as u32);
    }

    let (out_w, out_h) = transform.output_dimensions(cw as u32, ch as u32);
    let out_w = out_w as usize;
    let out_h = out_h as usize;

    if transform.rotation.is_right_angle() {
        // Fast path for 90/180/270 degree rotations
        let degrees = ((transform.rotation.degrees as i32 % 360) + 360) % 360;
        let mut rotated = vec![0.0f32; out_w * out_h * 3];

        match degrees {
            90 => {
                for y in 0..ch {
                    for x in 0..cw {
                        let src = (y * cw + x) * 3;
                        let dst = (x * out_w + (ch - 1 - y)) * 3;
                        rotated[dst] = flipped[src];
                        rotated[dst + 1] = flipped[src + 1];
                        rotated[dst + 2] = flipped[src + 2];
                    }
                }
            }
            180 => {
                for y in 0..ch {
                    for x in 0..cw {
                        let src = (y * cw + x) * 3;
                        let dst = ((ch - 1 - y) * cw + (cw - 1 - x)) * 3;
                        rotated[dst] = flipped[src];
                        rotated[dst + 1] = flipped[src + 1];
                        rotated[dst + 2] = flipped[src + 2];
                    }
                }
            }
            270 => {
                for y in 0..ch {
                    for x in 0..cw {
                        let src = (y * cw + x) * 3;
                        let dst = ((cw - 1 - x) * out_w + y) * 3;
                        rotated[dst] = flipped[src];
                        rotated[dst + 1] = flipped[src + 1];
                        rotated[dst + 2] = flipped[src + 2];
                    }
                }
            }
            _ => return (flipped, cw as u32, ch as u32),
        }
        (rotated, out_w as u32, out_h as u32)
    } else {
        // Arbitrary rotation with bilinear sampling
        let rad = transform.rotation.degrees.to_radians();
        let cos = rad.cos();
        let sin = rad.sin();
        let cx = cw as f32 / 2.0;
        let cy = ch as f32 / 2.0;
        let out_cx = out_w as f32 / 2.0;
        let out_cy = out_h as f32 / 2.0;

        let mut rotated = vec![0.0f32; out_w * out_h * 3];
        for oy in 0..out_h {
            for ox in 0..out_w {
                // Inverse map: output -> input
                let dx = ox as f32 - out_cx;
                let dy = oy as f32 - out_cy;
                let sx = dx * cos + dy * sin + cx;
                let sy = -dx * sin + dy * cos + cy;

                let dst = (oy * out_w + ox) * 3;
                if sx >= 0.0 && sy >= 0.0 && sx < cw as f32 && sy < ch as f32 {
                    // Bilinear interpolation
                    let x0 = sx.floor() as usize;
                    let y0 = sy.floor() as usize;
                    let x1 = (x0 + 1).min(cw - 1);
                    let y1 = (y0 + 1).min(ch - 1);
                    let fx = sx - x0 as f32;
                    let fy = sy - y0 as f32;

                    for c in 0..3 {
                        let v00 = flipped[(y0 * cw + x0) * 3 + c];
                        let v01 = flipped[(y0 * cw + x1) * 3 + c];
                        let v10 = flipped[(y1 * cw + x0) * 3 + c];
                        let v11 = flipped[(y1 * cw + x1) * 3 + c];
                        rotated[dst + c] = v00 * (1.0 - fx) * (1.0 - fy)
                            + v01 * fx * (1.0 - fy)
                            + v10 * (1.0 - fx) * fy
                            + v11 * fx * fy;
                    }
                }
            }
        }
        (rotated, out_w as u32, out_h as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crop_rect_full_frame() {
        let crop = CropRect::full_frame();
        assert!(crop.is_full_frame());
        let (x, y, w, h) = crop.to_pixels(100, 200);
        assert_eq!((x, y, w, h), (0, 0, 100, 200));
    }

    #[test]
    fn test_crop_rect_sanitize() {
        let mut crop = CropRect {
            x: 0.8,
            y: 0.8,
            width: 0.5,
            height: 0.5,
        };
        crop.sanitize();
        assert!(crop.x + crop.width <= 1.0);
        assert!(crop.y + crop.height <= 1.0);
    }

    #[test]
    fn test_rotation_sanitize() {
        let mut rot = Rotation { degrees: 270.0 };
        rot.sanitize();
        assert_eq!(rot.degrees, -90.0);

        let mut rot = Rotation { degrees: -270.0 };
        rot.sanitize();
        assert_eq!(rot.degrees, 90.0);
    }

    #[test]
    fn test_rotation_right_angle() {
        assert!(Rotation { degrees: 90.0 }.is_right_angle());
        assert!(Rotation { degrees: 180.0 }.is_right_angle());
        assert!(Rotation { degrees: -90.0 }.is_right_angle());
        assert!(!Rotation { degrees: 45.0 }.is_right_angle());
    }

    #[test]
    fn test_geometry_identity() {
        let t = GeometryTransform::identity();
        assert!(t.is_identity());
    }

    #[test]
    fn test_output_dimensions_no_rotation() {
        let t = GeometryTransform::identity();
        let (w, h) = t.output_dimensions(100, 200);
        assert_eq!((w, h), (100, 200));
    }

    #[test]
    fn test_output_dimensions_90_rotation() {
        let t = GeometryTransform {
            rotation: Rotation { degrees: 90.0 },
            ..GeometryTransform::identity()
        };
        let (w, h) = t.output_dimensions(100, 200);
        assert_eq!((w, h), (200, 100));
    }

    #[test]
    fn test_apply_geometry_identity() {
        let data = vec![0.5f32; 4 * 4 * 3];
        let t = GeometryTransform::identity();
        let (out, w, h) = apply_geometry(&data, 4, 4, &t);
        assert_eq!((w, h), (4, 4));
        assert_eq!(out.len(), data.len());
    }

    #[test]
    fn test_apply_geometry_crop() {
        let data: Vec<f32> = (0..4 * 4 * 3).map(|i| i as f32).collect();
        let t = GeometryTransform {
            crop: CropRect {
                x: 0.25,
                y: 0.25,
                width: 0.5,
                height: 0.5,
            },
            ..GeometryTransform::identity()
        };
        let (out, w, h) = apply_geometry(&data, 4, 4, &t);
        assert_eq!((w, h), (2, 2));
        assert_eq!(out.len(), 2 * 2 * 3);
    }

    #[test]
    fn test_apply_geometry_rotate_90() {
        // 2x2 image with distinct values
        let data = vec![
            1.0, 1.0, 1.0, 2.0, 2.0, 2.0, // row 0: A B
            3.0, 3.0, 3.0, 4.0, 4.0, 4.0, // row 1: C D
        ];
        let t = GeometryTransform {
            rotation: Rotation { degrees: 90.0 },
            ..GeometryTransform::identity()
        };
        let (out, w, h) = apply_geometry(&data, 2, 2, &t);
        assert_eq!((w, h), (2, 2));
        // After 90° CCW: C A / D B
        assert_eq!(out[0], 3.0); // C
        assert_eq!(out[3], 1.0); // A
    }

    #[test]
    fn test_apply_geometry_flip_horizontal() {
        let data = vec![
            1.0, 1.0, 1.0, 2.0, 2.0, 2.0, // A B
            3.0, 3.0, 3.0, 4.0, 4.0, 4.0, // C D
        ];
        let t = GeometryTransform {
            flip: Flip {
                horizontal: true,
                vertical: false,
            },
            ..GeometryTransform::identity()
        };
        let (out, w, h) = apply_geometry(&data, 2, 2, &t);
        assert_eq!((w, h), (2, 2));
        // After H-flip: B A / D C
        assert_eq!(out[0], 2.0); // B
        assert_eq!(out[3], 1.0); // A
    }
}
