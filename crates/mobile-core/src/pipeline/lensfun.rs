use super::LoadedRaw;
use std::ffi::{c_char, c_void, CString};
use std::path::Path;
use std::ptr;
use std::sync::{Mutex, MutexGuard, PoisonError};

const MAX_PROFILES: usize = 64;
const MAX_XML_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_DATABASE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DATABASE_FILES: usize = 256;
const SHIM_INVALID_ARGUMENT: i32 = 1;
const SHIM_LOAD_FAILED: i32 = 2;

static LENSFUN_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LensfunQuery {
    pub camera_make: String,
    pub camera_model: String,
    pub lens_make: String,
    pub lens_model: String,
}

impl LensfunQuery {
    pub fn new(
        camera_make: impl Into<String>,
        camera_model: impl Into<String>,
        lens_make: impl Into<String>,
        lens_model: impl Into<String>,
    ) -> Self {
        Self {
            camera_make: camera_make.into(),
            camera_model: camera_model.into(),
            lens_make: lens_make.into(),
            lens_model: lens_model.into(),
        }
    }
}

impl From<&LoadedRaw> for LensfunQuery {
    fn from(raw: &LoadedRaw) -> Self {
        Self::new(
            &raw.camera_make,
            &raw.camera_model,
            &raw.lens_make,
            &raw.lens_model,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LensfunCamera {
    pub maker: String,
    pub model: String,
    pub mount: String,
    pub crop_factor: Option<f32>,
    pub score: i32,
}

impl LensfunCamera {
    pub fn label(&self) -> String {
        label(&self.maker, &self.model)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LensfunProfile {
    pub maker: String,
    pub model: String,
    pub mount: String,
    pub crop_factor: Option<f32>,
    pub min_focal: Option<f32>,
    pub max_focal: Option<f32>,
    pub min_aperture: Option<f32>,
    pub max_aperture: Option<f32>,
    pub score: i32,
}

impl LensfunProfile {
    pub fn label(&self) -> String {
        label(&self.maker, &self.model)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LensfunCatalog {
    pub camera: Option<LensfunCamera>,
    pub profiles: Vec<LensfunProfile>,
    pub auto_match: Option<LensfunProfile>,
    pub compatible: bool,
    pub truncated: bool,
    pub total_matches: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum LensfunError {
    #[error("Invalid Lensfun query: {0}")]
    InvalidQuery(String),
    #[error("Lensfun database error: {0}")]
    Database(String),
    #[error("Lensfun returned invalid data: {0}")]
    InvalidResponse(String),
    #[error("Lensfun I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct LensfunDatabase {
    raw: *mut c_void,
}

impl LensfunDatabase {
    pub fn load_default() -> Result<Self, LensfunError> {
        Self::open(None)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, LensfunError> {
        let path = path.as_ref();
        let directory = validate_database_path(path)?;
        let path_string = path_cstring(path)?;
        Self::open(Some((&path_string, directory)))
    }

    fn open(path: Option<(&CString, bool)>) -> Result<Self, LensfunError> {
        let _guard = native_lock();
        let raw = unsafe { ffi::pictrix_lensfun_create() };
        if raw.is_null() {
            return Err(LensfunError::Database(
                "could not allocate a database".to_string(),
            ));
        }
        let code = unsafe {
            match path {
                Some((path, directory)) => {
                    ffi::pictrix_lensfun_load(raw, path.as_ptr(), i32::from(directory))
                }
                None => ffi::pictrix_lensfun_load_default(raw),
            }
        };
        if code != 0 {
            unsafe { ffi::pictrix_lensfun_destroy(raw) };
            return Err(LensfunError::Database(match code {
                SHIM_INVALID_ARGUMENT => "invalid native load argument".to_string(),
                SHIM_LOAD_FAILED => "the XML database could not be loaded".to_string(),
                other => format!("native load failed with code {other}"),
            }));
        }
        Ok(Self { raw })
    }

    pub fn match_profiles(&self, query: &LensfunQuery) -> Result<LensfunCatalog, LensfunError> {
        let camera_maker = query_cstring(&query.camera_make, "camera maker")?;
        let camera_model = query_cstring(&query.camera_model, "camera model")?;
        let lens_maker = optional_query_cstring(&query.lens_make, "lens maker")?;
        let lens_model = query_cstring(&query.lens_model, "lens model")?;
        let _guard = native_lock();
        let match_size = unsafe { ffi::pictrix_lensfun_match_size() };
        let profile_size = unsafe { ffi::pictrix_lensfun_profile_size() };
        if match_size != std::mem::size_of::<ffi::PictrixLensfunMatch>()
            || profile_size != std::mem::size_of::<ffi::PictrixLensfunProfile>()
        {
            return Err(LensfunError::InvalidResponse(format!(
                "native ABI sizes are {match_size}/{profile_size}, Rust sizes are {}/{}",
                std::mem::size_of::<ffi::PictrixLensfunMatch>(),
                std::mem::size_of::<ffi::PictrixLensfunProfile>()
            )));
        }
        let mut native_match: ffi::PictrixLensfunMatch = unsafe { std::mem::zeroed() };
        let mut native_profiles =
            vec![unsafe { std::mem::zeroed::<ffi::PictrixLensfunProfile>() }; MAX_PROFILES];
        let code = unsafe {
            ffi::pictrix_lensfun_match(
                self.raw,
                camera_maker.as_ptr(),
                camera_model.as_ptr(),
                lens_maker
                    .as_ref()
                    .map_or(ptr::null(), |value| value.as_ptr()),
                lens_model.as_ptr(),
                &mut native_match,
                native_profiles.as_mut_ptr(),
                native_profiles.len(),
            )
        };
        if code != 0 {
            return Err(LensfunError::Database(format!(
                "native profile search failed with code {code}"
            )));
        }
        convert_match(native_match, &native_profiles, query)
    }
}

impl Drop for LensfunDatabase {
    fn drop(&mut self) {
        let _guard = native_lock();
        unsafe { ffi::pictrix_lensfun_destroy(self.raw) };
    }
}

pub fn lensfun_catalog(raw: &LoadedRaw) -> Result<LensfunCatalog, LensfunError> {
    let query = LensfunQuery::from(raw);
    let database = match std::env::var_os("PICTRIX_LENSFUN_DB") {
        Some(path) => LensfunDatabase::load(path)?,
        None => LensfunDatabase::load_default()?,
    };
    database.match_profiles(&query)
}

fn native_lock() -> MutexGuard<'static, ()> {
    LENSFUN_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn query_cstring(value: &str, field: &str) -> Result<CString, LensfunError> {
    CString::new(value.trim())
        .map_err(|_| LensfunError::InvalidQuery(format!("{field} contains an interior NUL byte")))
}

fn optional_query_cstring(value: &str, field: &str) -> Result<Option<CString>, LensfunError> {
    if value.trim().is_empty() {
        Ok(None)
    } else {
        query_cstring(value, field).map(Some)
    }
}

fn path_cstring(path: &Path) -> Result<CString, LensfunError> {
    let value = path.to_str().ok_or_else(|| {
        LensfunError::InvalidQuery("database path is not valid UTF-8".to_string())
    })?;
    CString::new(value).map_err(|_| {
        LensfunError::InvalidQuery("database path contains an interior NUL byte".to_string())
    })
}

fn validate_database_path(path: &Path) -> Result<bool, LensfunError> {
    let metadata = std::fs::metadata(path)?;
    if metadata.is_file() {
        validate_xml_size(&metadata)?;
        return Ok(false);
    }
    if !metadata.is_dir() {
        return Err(LensfunError::InvalidQuery(format!(
            "{} is not a regular XML file or directory",
            path.display()
        )));
    }
    let mut entries = 0usize;
    let mut xml_files = 0usize;
    let mut total_bytes = 0u64;
    for entry in std::fs::read_dir(path)? {
        entries += 1;
        if entries > MAX_DATABASE_FILES {
            return Err(LensfunError::Database(format!(
                "directory exceeds the {MAX_DATABASE_FILES} entry limit"
            )));
        }
        let entry = entry?;
        let metadata = entry.metadata()?;
        if !metadata.is_file()
            || !entry
                .path()
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case("xml"))
        {
            continue;
        }
        validate_xml_size(&metadata)?;
        xml_files += 1;
        total_bytes = total_bytes
            .checked_add(metadata.len())
            .ok_or_else(|| LensfunError::Database("database byte count overflow".to_string()))?;
        if total_bytes > MAX_DATABASE_BYTES {
            return Err(LensfunError::Database(format!(
                "directory exceeds the {MAX_DATABASE_BYTES} byte limit"
            )));
        }
    }
    if xml_files == 0 {
        return Err(LensfunError::Database(format!(
            "{} contains no XML database files",
            path.display()
        )));
    }
    Ok(true)
}

fn validate_xml_size(metadata: &std::fs::Metadata) -> Result<(), LensfunError> {
    if metadata.len() == 0 || metadata.len() > MAX_XML_FILE_BYTES {
        return Err(LensfunError::Database(format!(
            "XML file size {} is outside 1..={MAX_XML_FILE_BYTES} bytes",
            metadata.len()
        )));
    }
    Ok(())
}

fn convert_match(
    native: ffi::PictrixLensfunMatch,
    native_profiles: &[ffi::PictrixLensfunProfile],
    query: &LensfunQuery,
) -> Result<LensfunCatalog, LensfunError> {
    if native.camera_found > 1 || native.compatible > 1 || native.truncated > 1 {
        return Err(LensfunError::InvalidResponse(
            "boolean fields contain invalid values".to_string(),
        ));
    }
    if native.compatible != 0 && native.camera_found == 0 {
        return Err(LensfunError::InvalidResponse(
            "a compatible match was returned without a camera".to_string(),
        ));
    }
    let count = native.profile_count as usize;
    let total = native.total_count as usize;
    if count > MAX_PROFILES || count > total || native_profiles.len() < count {
        return Err(LensfunError::InvalidResponse(format!(
            "profile count {count} is invalid for total {total}"
        )));
    }
    if (native.truncated != 0) != (total > count) {
        return Err(LensfunError::InvalidResponse(
            "truncation flag disagrees with profile counts".to_string(),
        ));
    }
    let camera = if native.camera_found != 0 {
        Some(convert_camera(&native.camera)?)
    } else {
        None
    };
    let profiles = native_profiles[..count]
        .iter()
        .map(convert_profile)
        .collect::<Result<Vec<_>, _>>()?;
    let auto_match = exact_auto_match(query, &profiles);
    Ok(LensfunCatalog {
        camera,
        profiles,
        auto_match,
        compatible: native.compatible != 0,
        truncated: native.truncated != 0,
        total_matches: total,
    })
}

fn convert_camera(native: &ffi::PictrixLensfunCamera) -> Result<LensfunCamera, LensfunError> {
    let maker = text(&native.maker, "camera maker")?;
    let model = text(&native.model, "camera model")?;
    if maker.is_empty() && model.is_empty() {
        return Err(LensfunError::InvalidResponse(
            "camera has no maker or model".to_string(),
        ));
    }
    Ok(LensfunCamera {
        maker,
        model,
        mount: text(&native.mount, "camera mount")?,
        crop_factor: optional_positive(native.crop_factor, "camera crop factor")?,
        score: native.score,
    })
}

fn convert_profile(native: &ffi::PictrixLensfunProfile) -> Result<LensfunProfile, LensfunError> {
    let maker = text(&native.maker, "lens maker")?;
    let model = text(&native.model, "lens model")?;
    if maker.is_empty() && model.is_empty() {
        return Err(LensfunError::InvalidResponse(
            "lens profile has no maker or model".to_string(),
        ));
    }
    let min_focal = optional_positive(native.min_focal, "minimum focal length")?;
    let max_focal = optional_positive(native.max_focal, "maximum focal length")?;
    let min_aperture = optional_positive(native.min_aperture, "minimum aperture")?;
    let max_aperture = optional_positive(native.max_aperture, "maximum aperture")?;
    validate_range(min_focal, max_focal, "focal length")?;
    validate_range(min_aperture, max_aperture, "aperture")?;
    Ok(LensfunProfile {
        maker,
        model,
        mount: text(&native.mount, "lens mount")?,
        crop_factor: optional_positive(native.crop_factor, "lens crop factor")?,
        min_focal,
        max_focal,
        min_aperture,
        max_aperture,
        score: native.score,
    })
}

fn optional_positive(value: f32, field: &str) -> Result<Option<f32>, LensfunError> {
    if value == 0.0 {
        Ok(None)
    } else if !value.is_finite() || value < 0.0 {
        Err(LensfunError::InvalidResponse(format!(
            "{field} is {value}, expected a finite positive value or zero"
        )))
    } else {
        Ok(Some(value))
    }
}

fn validate_range(
    minimum: Option<f32>,
    maximum: Option<f32>,
    field: &str,
) -> Result<(), LensfunError> {
    if let (Some(minimum), Some(maximum)) = (minimum, maximum) {
        if minimum > maximum {
            return Err(LensfunError::InvalidResponse(format!(
                "minimum {field} {minimum} exceeds maximum {maximum}"
            )));
        }
    }
    Ok(())
}

fn text(value: &[c_char], field: &str) -> Result<String, LensfunError> {
    let length = value
        .iter()
        .position(|character| *character == 0)
        .ok_or_else(|| LensfunError::InvalidResponse(format!("{field} is not NUL terminated")))?;
    let bytes = value[..length]
        .iter()
        .map(|character| *character as u8)
        .collect::<Vec<_>>();
    String::from_utf8(bytes)
        .map(|value| value.trim().to_string())
        .map_err(|error| LensfunError::InvalidResponse(format!("{field} is not UTF-8: {error}")))
}

fn exact_auto_match(query: &LensfunQuery, profiles: &[LensfunProfile]) -> Option<LensfunProfile> {
    let query_model = normalize(&query.lens_model);
    if query_model.is_empty() {
        return None;
    }
    let query_maker = normalize(&query.lens_make);
    let suffix = format!(" {query_model}");
    let mut matches = profiles.iter().filter(|profile| {
        let candidate_model = normalize(&profile.model);
        let model_matches = candidate_model == query_model || candidate_model.ends_with(&suffix);
        let maker_matches = query_maker.is_empty() || normalize(&profile.maker) == query_maker;
        model_matches && maker_matches
    });
    let first = matches.next()?;
    if matches.next().is_none() {
        Some(first.clone())
    } else {
        None
    }
}

fn normalize(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn label(maker: &str, model: &str) -> String {
    match (maker.trim(), model.trim()) {
        ("", model) => model.to_string(),
        (maker, "") => maker.to_string(),
        (maker, model) => format!("{maker} {model}"),
    }
}

#[allow(dead_code, non_camel_case_types, non_snake_case)]
mod ffi {
    use super::{c_char, c_void};

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct PictrixLensfunCamera {
        pub maker: [c_char; 128],
        pub model: [c_char; 128],
        pub mount: [c_char; 64],
        pub crop_factor: f32,
        pub score: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct PictrixLensfunProfile {
        pub maker: [c_char; 128],
        pub model: [c_char; 128],
        pub mount: [c_char; 64],
        pub crop_factor: f32,
        pub min_focal: f32,
        pub max_focal: f32,
        pub min_aperture: f32,
        pub max_aperture: f32,
        pub score: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct PictrixLensfunMatch {
        pub camera_found: u32,
        pub camera: PictrixLensfunCamera,
        pub compatible: u32,
        pub truncated: u32,
        pub profile_count: u32,
        pub total_count: u32,
    }

    extern "C" {
        pub fn pictrix_lensfun_match_size() -> usize;
        pub fn pictrix_lensfun_profile_size() -> usize;
        pub fn pictrix_lensfun_create() -> *mut c_void;
        pub fn pictrix_lensfun_destroy(context: *mut c_void);
        pub fn pictrix_lensfun_load_default(context: *mut c_void) -> i32;
        pub fn pictrix_lensfun_load(
            context: *mut c_void,
            path: *const c_char,
            directory: i32,
        ) -> i32;
        pub fn pictrix_lensfun_match(
            context: *mut c_void,
            camera_maker: *const c_char,
            camera_model: *const c_char,
            lens_maker: *const c_char,
            lens_model: *const c_char,
            matching: *mut PictrixLensfunMatch,
            profiles: *mut PictrixLensfunProfile,
            capacity: usize,
        ) -> i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canon_raw() -> LoadedRaw {
        let mut raw = LoadedRaw::synthetic(16, 16, super::super::CfaKind::BayerRggb);
        raw.camera_make = "Canon".to_string();
        raw.camera_model = "EOS 5D Mark II".to_string();
        raw.lens_make = "Canon".to_string();
        raw.lens_model = "EF 50mm f/1.4 USM".to_string();
        raw.focal_length = 50.0;
        raw
    }

    fn database() -> LensfunDatabase {
        match std::env::var_os("PICTRIX_LENSFUN_DB") {
            Some(path) => LensfunDatabase::load(path).unwrap(),
            None => LensfunDatabase::load_default().unwrap(),
        }
    }

    #[test]
    fn finds_a_real_camera_and_lens_profile() {
        let catalog = lensfun_catalog(&canon_raw()).unwrap();
        let camera = catalog.camera.expect("real camera profile");
        assert_eq!(camera.maker, "Canon");
        assert!(camera.model.ends_with("EOS 5D Mark II"));
        assert_eq!(camera.mount, "Canon EF");
        assert_eq!(camera.crop_factor, Some(1.0));
        let matched = catalog.auto_match.expect("unambiguous real lens profile");
        assert_eq!(matched.maker, "Canon");
        assert!(matched.model.ends_with("EF 50mm f/1.4 USM"));
        assert_eq!(matched.mount, "Canon EF");
        assert_eq!(matched.crop_factor, Some(1.0));
        assert_eq!(matched.min_focal, Some(50.0));
        assert_eq!(matched.max_focal, Some(50.0));
        assert!(catalog.compatible);
        assert!(!catalog.truncated);
    }

    #[test]
    fn unknown_camera_still_searches_the_global_lens_database() {
        let mut raw = canon_raw();
        raw.camera_make = "Unknown".to_string();
        raw.camera_model = "Unknown".to_string();
        raw.lens_model = "Canon EF 50mm f/1.4 USM".to_string();
        let catalog = lensfun_catalog(&raw).unwrap();
        assert!(catalog.camera.is_none());
        assert!(!catalog.compatible);
        assert!(catalog.profiles.iter().any(|profile| {
            profile.maker == "Canon" && profile.model == "Canon EF 50mm f/1.4 USM"
        }));
    }

    #[test]
    fn ambiguous_lens_name_is_not_automatically_selected() {
        let database = database();
        let query = LensfunQuery::new("Unknown", "Unknown", "", "50mm");
        let catalog = database.match_profiles(&query).unwrap();
        assert!(!catalog.profiles.is_empty());
        assert!(catalog.auto_match.is_none());
    }

    #[test]
    fn invalid_xml_is_an_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("broken.xml");
        std::fs::write(&path, "not a lens database").unwrap();
        assert!(LensfunDatabase::load(path).is_err());
    }

    #[test]
    fn interior_nul_in_a_query_is_an_error() {
        let database = database();
        let query = LensfunQuery::new("Canon", "EOS 5D Mark II", "Canon", "bad\0lens");
        assert!(matches!(
            database.match_profiles(&query),
            Err(LensfunError::InvalidQuery(_))
        ));
    }
}
