//! Quality tier suitability ratings.
//!
//! Rates how suitable each quality tier is for the current device,
//! helping users make informed decisions about model downloads.

use crate::config::{DeviceCapabilities, QualityTier};
use serde::{Deserialize, Serialize};

/// Suitability rating for a quality tier on a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SuitabilityRating {
    /// Not recommended — will likely fail or be extremely slow.
    NotRecommended,
    /// Usable but may be slow.
    Usable,
    /// Good balance of speed and quality.
    Recommended,
    /// Optimal for this device.
    Optimal,
}

impl SuitabilityRating {
    pub fn label(&self) -> &'static str {
        match self {
            SuitabilityRating::NotRecommended => "Not Recommended",
            SuitabilityRating::Usable => "Usable",
            SuitabilityRating::Recommended => "Recommended",
            SuitabilityRating::Optimal => "Optimal",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            SuitabilityRating::NotRecommended => {
                "This model may not run on your device or will be very slow."
            }
            SuitabilityRating::Usable => {
                "This model will work but may take longer than expected."
            }
            SuitabilityRating::Recommended => {
                "Good balance of speed and quality for your device."
            }
            SuitabilityRating::Optimal => {
                "Best possible quality with fast inference on your device."
            }
        }
    }
}

/// Rate the suitability of a quality tier for a device.
pub fn rate_suitability(caps: &DeviceCapabilities, tier: QualityTier) -> SuitabilityRating {
    let available_gb = caps.available_ram_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let has_gpu = caps.gpu_inference_supported && caps.gpu_memory_bytes > 0;

    match tier {
        QualityTier::Fast => {
            if available_gb >= 2.0 {
                SuitabilityRating::Optimal
            } else {
                SuitabilityRating::Recommended
            }
        }
        QualityTier::Balanced => {
            if available_gb >= 6.0 && has_gpu {
                SuitabilityRating::Optimal
            } else if available_gb >= 4.0 {
                SuitabilityRating::Recommended
            } else if available_gb >= 2.0 {
                SuitabilityRating::Usable
            } else {
                SuitabilityRating::NotRecommended
            }
        }
        QualityTier::Best => {
            if available_gb >= 12.0 && has_gpu {
                SuitabilityRating::Optimal
            } else if available_gb >= 8.0 {
                SuitabilityRating::Recommended
            } else if available_gb >= 4.0 {
                SuitabilityRating::Usable
            } else {
                SuitabilityRating::NotRecommended
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_low_end_device_ratings() {
        let caps = DeviceCapabilities::low_end();
        // Low-end (1GB RAM, no GPU): Fast is Recommended, Best is NotRecommended
        assert_eq!(
            rate_suitability(&caps, QualityTier::Fast),
            SuitabilityRating::Recommended
        );
        assert_eq!(
            rate_suitability(&caps, QualityTier::Best),
            SuitabilityRating::NotRecommended
        );
    }

    #[test]
    fn test_high_end_device_ratings() {
        let caps = DeviceCapabilities::high_end();
        assert_eq!(
            rate_suitability(&caps, QualityTier::Best),
            SuitabilityRating::Optimal
        );
        assert_eq!(
            rate_suitability(&caps, QualityTier::Fast),
            SuitabilityRating::Optimal
        );
    }

    #[test]
    fn test_rating_ordering() {
        assert!(SuitabilityRating::NotRecommended < SuitabilityRating::Usable);
        assert!(SuitabilityRating::Usable < SuitabilityRating::Recommended);
        assert!(SuitabilityRating::Recommended < SuitabilityRating::Optimal);
    }

    #[test]
    fn test_rating_labels() {
        assert_eq!(SuitabilityRating::Optimal.label(), "Optimal");
        assert_eq!(SuitabilityRating::NotRecommended.label(), "Not Recommended");
    }
}
