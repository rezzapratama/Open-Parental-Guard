//! Lokasi, geofence, dan SOS bersama.
//!
//! Logika non-OS tinggal di sini: validasi zona, jarak, histeresis, kebijakan
//! sampel, batas laju SOS, dan teks SMS cadangan. Shim Android hanya memakai
//! `LocationManager` dan `SmsManager`.

pub mod geo;
pub mod geofence;
pub mod model;
pub mod sampling;
pub mod sos;

pub use geo::{haversine_m, zones_containing};
pub use geofence::{GeofenceEvaluator, GeofenceTransition};
pub use model::{LocationError, LocationFix, Zone};
pub use sampling::SamplingPolicy;
pub use sos::{sms_text, sos_allowed};

/// Validasi zona dari dashboard sebelum disimpan atau dikirim.
#[uniffi::export]
pub fn validate_zone(zone: Zone) -> Result<(), LocationError> {
    zone.validate()
}
