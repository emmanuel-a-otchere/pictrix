//! Processing pipeline module system.
//!
//! Ported from CalibRaw's `pipeline/mod.rs`. Each module has a single clear
//! ownership domain. New stacking modules are organized under `stack/`.

pub mod alignment;
pub mod basicadj;
pub mod develop;
pub mod geometry;
pub mod image_loader;
pub mod lensfun;
pub mod noise;
pub(crate) mod panorama;
pub(crate) mod pyramid;
pub mod raw_loader;
pub mod sigmoid;
pub mod stack;

pub use alignment::{Alignment, Registration};
pub use basicadj::{
    ExposureParams, HighlightReconstructionMethod, PointCurve, Treatment, WhiteBalance,
    MAX_POINT_CURVE_POINTS, MAX_TEMPERATURE_KELVIN, MIN_TEMPERATURE_KELVIN,
};
pub use geometry::{apply_geometry, CropRect, Flip, GeometryTransform, Rotation};
pub use image_loader::{load_image, ImageLoadError, LoadedImage};
pub use lensfun::{
    lensfun_catalog, LensfunCamera, LensfunCatalog, LensfunDatabase, LensfunError, LensfunProfile,
    LensfunQuery,
};
pub use noise::{apply_noise_reduction, DenoiseQuality, NoiseProfile, NoiseReductionParams};
pub use raw_loader::{
    is_raw_extension, load_raw_file, load_raw_file_with_backend, CaptureMetadata, CfaKind,
    LibRawDecoder, LoadedRaw, MockRawDecoder, RawBackend, RawDecoder, RawError, RawlerDecoder,
    SensorSamples,
};
pub use sigmoid::{
    coefficients as sigmoid_coefficients, SigmoidCoefficients, SigmoidColorProcessing,
    SigmoidParams,
};
pub use stack::{StackInput, StackKind, StackOperation, StackOutput, StackProgress};
