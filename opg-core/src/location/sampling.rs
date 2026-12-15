//! Kebijakan frekuensi sampel lokasi.

use crate::location::geo::haversine_m;
use crate::location::model::LocationFix;
use serde::{Deserialize, Serialize};

/// Interval minimum dan jarak minimum antar sampel yang dikirim.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SamplingPolicy {
    pub min_interval_s: u64,
    pub min_distance_m: f64,
}

impl Default for SamplingPolicy {
    fn default() -> Self {
        Self {
            min_interval_s: 60,
            min_distance_m: 50.0,
        }
    }
}

impl SamplingPolicy {
    /// Terima sampel bila cukup waktu ATAU cukup jarak sejak sampel terakhir.
    pub fn accepts(&self, last: Option<&LocationFix>, next: &LocationFix) -> bool {
        let Some(last) = last else {
            return true;
        };
        let elapsed_ms = next.time_ms.saturating_sub(last.time_ms);
        let moved_m = haversine_m(last.lat, last.lon, next.lat, next.lon);
        elapsed_ms >= self.min_interval_s.saturating_mul(1000) || moved_m >= self.min_distance_m
    }
}

/// Terima sampel berikutnya memakai kebijakan bawaan 60 detik / 50 meter.
#[uniffi::export]
pub fn should_sample(last: Option<LocationFix>, next: LocationFix) -> bool {
    SamplingPolicy::default().accepts(last.as_ref(), &next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(time_ms: u64, lat: f64, lon: f64) -> LocationFix {
        LocationFix {
            lat,
            lon,
            accuracy_m: 5.0,
            time_ms,
            trusted: true,
        }
    }

    #[test]
    fn first_sample_always_accepted() {
        assert!(SamplingPolicy::default().accepts(None, &fix(1, -6.2, 106.8)));
    }

    #[test]
    fn still_and_soon_is_rejected() {
        let last = fix(0, -6.2, 106.8);
        let next = fix(30_000, -6.2, 106.8);
        assert!(!SamplingPolicy::default().accepts(Some(&last), &next));
    }

    #[test]
    fn sixty_seconds_accepts_even_without_moving() {
        let last = fix(0, -6.2, 106.8);
        let next = fix(60_000, -6.2, 106.8);
        assert!(SamplingPolicy::default().accepts(Some(&last), &next));
    }

    #[test]
    fn fifty_meters_accepts_before_the_interval() {
        let last = fix(0, 0.0, 0.0);
        // 0,0005 derajat lintang sekitar 55 meter.
        let next = fix(5_000, 0.0005, 0.0);
        assert!(SamplingPolicy::default().accepts(Some(&last), &next));
    }

    #[test]
    fn clock_going_back_does_not_count_as_elapsed() {
        let last = fix(100_000, -6.2, 106.8);
        let next = fix(50_000, -6.2, 106.8);
        assert!(!SamplingPolicy::default().accepts(Some(&last), &next));
    }
}
