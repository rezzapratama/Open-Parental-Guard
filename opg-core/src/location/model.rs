//!
//! Semua tipe di sini dipakai bersama oleh Rust, UniFFI (Android), dan
//! dashboard desktop (crate langsung). Bentuk JSON mengikuti
//! `specs/004-location-geofence-sos/data-model.md`.

use serde::{Deserialize, Serialize};

/// Batas atas radius zona: 50 km.
pub const MAX_RADIUS_M: f64 = 50_000.0;
/// Batas atas panjang nama zona.
pub const MAX_ZONE_NAME: usize = 64;

/// Zona melingkar bernama milik satu pasangan perangkat.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
}

impl Zone {
    /// Nama tidak kosong, koordinat valid, radius di antara nol dan 50 km.
    pub fn validate(&self) -> Result<(), LocationError> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_ZONE_NAME {
            return Err(LocationError::InvalidZone);
        }
        if !valid_coords(self.lat, self.lon)
            || !(0.0..=MAX_RADIUS_M).contains(&self.radius_m)
            || self.radius_m <= 0.0
        {
            return Err(LocationError::InvalidZone);
        }
        Ok(())
    }
}

/// Satu pembacaan lokasi dari platform.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct LocationFix {
    pub lat: f64,
    pub lon: f64,
    pub accuracy_m: f64,
    pub time_ms: u64,
    /// false bila Android melaporkan mock location.
    pub trusted: bool,
}

impl Default for LocationFix {
    fn default() -> Self {
        Self {
            lat: 0.0,
            lon: 0.0,
            accuracy_m: 0.0,
            time_ms: 0,
            trusted: true,
        }
    }
}

impl LocationFix {
    /// Koordinat dalam rentang, akurasi tidak negatif.
    pub fn validate(&self) -> Result<(), LocationError> {
        if !valid_coords(self.lat, self.lon) || self.accuracy_m < 0.0 || self.accuracy_m.is_nan() {
            return Err(LocationError::InvalidLocation);
        }
        Ok(())
    }
}

pub(crate) fn valid_coords(lat: f64, lon: f64) -> bool {
    (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
        && !lat.is_nan()
        && !lon.is_nan()
}

/// Kesalahan data lokasi atau zona.
#[derive(Debug, thiserror::Error, uniffi::Error, PartialEq, Eq)]
pub enum LocationError {
    #[error("invalid zone")]
    InvalidZone,
    #[error("invalid location")]
    InvalidLocation,
    #[error("invalid geofence state")]
    InvalidState,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> Zone {
        Zone {
            name: "Sekolah".into(),
            lat: -6.2,
            lon: 106.8,
            radius_m: 300.0,
        }
    }

    #[test]
    fn valid_zone_passes() {
        assert_eq!(zone().validate(), Ok(()));
    }

    #[test]
    fn zone_needs_name_and_positive_radius() {
        for broken in [
            Zone {
                name: "  ".into(),
                ..zone()
            },
            Zone {
                radius_m: 0.0,
                ..zone()
            },
            Zone {
                radius_m: -5.0,
                ..zone()
            },
            Zone {
                radius_m: MAX_RADIUS_M + 1.0,
                ..zone()
            },
            Zone {
                lat: 91.0,
                ..zone()
            },
            Zone {
                lon: -181.0,
                ..zone()
            },
            Zone {
                name: "x".repeat(MAX_ZONE_NAME + 1),
                ..zone()
            },
        ] {
            assert_eq!(
                broken.validate(),
                Err(LocationError::InvalidZone),
                "{broken:?}"
            );
        }
    }

    #[test]
    fn fix_rejects_bad_coords_and_accuracy() {
        let fix = LocationFix {
            lat: -6.2,
            lon: 106.8,
            accuracy_m: 12.0,
            time_ms: 1,
            trusted: true,
        };
        assert_eq!(fix.validate(), Ok(()));
        assert_eq!(
            LocationFix {
                accuracy_m: -1.0,
                ..fix
            }
            .validate(),
            Err(LocationError::InvalidLocation)
        );
        assert_eq!(
            LocationFix {
                lat: f64::NAN,
                ..fix
            }
            .validate(),
            Err(LocationError::InvalidLocation)
        );
    }

    #[test]
    fn fix_json_defaults_trusted_to_true() {
        let fix: LocationFix =
            serde_json::from_str(r#"{"lat":1.0,"lon":2.0,"accuracy_m":3.0,"time_ms":4}"#).unwrap();
        assert!(fix.trusted);
    }
}
