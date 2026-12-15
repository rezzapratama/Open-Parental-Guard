//! Mesin geofence: seed diam-diam, histeresis radius, transisi per zona.

use crate::location::geo::haversine_m;
use crate::location::model::{LocationError, LocationFix, Zone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// Margin keluar dalam meter. Keluar hanya bila jarak melebihi radius + margin,
/// agar noise GPS di batas radius tidak menghasilkan pasangan masuk/keluar.
pub const EXIT_MARGIN_M: f64 = 25.0;

/// Satu transisi zona yang harus dikirim ke dashboard.
#[derive(uniffi::Record, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GeofenceTransition {
    pub zone: String,
    /// true = masuk, false = keluar.
    pub entered: bool,
    pub time_ms: u64,
}

/// State evaluator yang dapat disimpan sebagai JSON kecil di ponsel.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
struct GeofenceState {
    seeded: bool,
    inside: BTreeSet<String>,
}

impl GeofenceState {
    fn evaluate(&mut self, zones: &[Zone], fix: &LocationFix) -> Vec<GeofenceTransition> {
        let valid: Vec<&Zone> = zones.iter().filter(|z| z.validate().is_ok()).collect();
        // Zona yang dihapus dilupakan tanpa peristiwa, supaya zona bernama sama
        // yang dibuat ulang memulai dari seed baru.
        let names: BTreeSet<&str> = valid.iter().map(|z| z.name.trim()).collect();
        self.inside.retain(|name| names.contains(name.as_str()));

        if !self.seeded {
            self.inside = valid
                .iter()
                .filter(|z| haversine_m(z.lat, z.lon, fix.lat, fix.lon) <= z.radius_m)
                .map(|z| z.name.trim().to_string())
                .collect();
            self.seeded = true;
            return Vec::new();
        }

        let mut out = Vec::new();
        for zone in valid {
            let name = zone.name.trim().to_string();
            let inside = self.inside.contains(&name);
            let distance = haversine_m(zone.lat, zone.lon, fix.lat, fix.lon);
            if !inside && distance <= zone.radius_m {
                self.inside.insert(name.clone());
                out.push(GeofenceTransition {
                    zone: name,
                    entered: true,
                    time_ms: fix.time_ms,
                });
            } else if inside && distance > zone.radius_m + EXIT_MARGIN_M {
                self.inside.remove(&name);
                out.push(GeofenceTransition {
                    zone: name,
                    entered: false,
                    time_ms: fix.time_ms,
                });
            }
        }
        out.sort_by(|a, b| a.zone.cmp(&b.zone).then(a.entered.cmp(&b.entered)));
        out
    }
}

/// Objek stateful yang dipegang agen Android; state dapat disimpan dan dimuat.
#[derive(uniffi::Object)]
pub struct GeofenceEvaluator {
    state: Mutex<GeofenceState>,
}

#[uniffi::export]
impl GeofenceEvaluator {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(GeofenceState::default()),
        })
    }

    /// Muat state dari JSON yang disimpan sebelumnya. State lama dipertahankan
    /// bila JSON tidak valid.
    pub fn load_state_json(&self, json: String) -> Result<(), LocationError> {
        let parsed: GeofenceState =
            serde_json::from_str(&json).map_err(|_| LocationError::InvalidState)?;
        *self.lock() = parsed;
        Ok(())
    }

    /// State untuk disimpan ponsel.
    pub fn state_json(&self) -> String {
        serde_json::to_string(&*self.lock()).unwrap_or_else(|_| "{}".to_string())
    }

    /// Evaluasi satu fix terhadap zona. Transisi dikembalikan sekali per perubahan.
    pub fn evaluate(&self, zones: Vec<Zone>, fix: LocationFix) -> Vec<GeofenceTransition> {
        self.lock().evaluate(&zones, &fix)
    }
}

impl GeofenceEvaluator {
    fn lock(&self) -> std::sync::MutexGuard<'_, GeofenceState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str, radius_m: f64) -> Zone {
        Zone {
            name: name.into(),
            lat: 0.0,
            lon: 0.0,
            radius_m,
        }
    }

    fn fix(lat: f64, time_ms: u64) -> LocationFix {
        LocationFix {
            lat,
            lon: 0.0,
            accuracy_m: 5.0,
            time_ms,
            trusted: true,
        }
    }

    // 0,001 derajat lintang sekitar 111 meter.
    fn at_m(meters: f64) -> f64 {
        meters / 111_195.0
    }

    #[test]
    fn first_evaluation_seeds_silently() {
        let mut state = GeofenceState::default();
        assert!(state
            .evaluate(&[zone("Rumah", 500.0)], &fix(0.0, 1))
            .is_empty());
        assert!(state.seeded);
        assert!(state.inside.contains("Rumah"));
    }

    #[test]
    fn entering_and_leaving_yield_one_event_each() {
        let mut state = GeofenceState::default();
        state.evaluate(&[zone("Rumah", 500.0)], &fix(at_m(900.0), 1));
        let enter = state.evaluate(&[zone("Rumah", 500.0)], &fix(0.0, 2));
        assert_eq!(enter.len(), 1);
        assert!(enter[0].entered);
        assert_eq!(enter[0].zone, "Rumah");
        // Masih di dalam: tidak ada peristiwa baru.
        assert!(state
            .evaluate(&[zone("Rumah", 500.0)], &fix(0.0, 3))
            .is_empty());
        let exit = state.evaluate(&[zone("Rumah", 500.0)], &fix(at_m(900.0), 4));
        assert_eq!(exit.len(), 1);
        assert!(!exit[0].entered);
    }

    #[test]
    fn hysteresis_ignores_noise_at_the_edge() {
        let mut state = GeofenceState::default();
        state.evaluate(&[zone("Sekolah", 300.0)], &fix(0.0, 1));
        // Sedikit di luar radius tetapi masih di dalam radius + 25 m.
        let noisy = state.evaluate(&[zone("Sekolah", 300.0)], &fix(at_m(310.0), 2));
        assert!(noisy.is_empty());
        // Lewat margin: keluar.
        let exit = state.evaluate(&[zone("Sekolah", 300.0)], &fix(at_m(340.0), 3));
        assert_eq!(exit.len(), 1);
        assert!(!exit[0].entered);
    }

    #[test]
    fn overlapping_zones_each_report_their_own_event() {
        let mut state = GeofenceState::default();
        state.evaluate(
            &[zone("A", 300.0), zone("B", 600.0)],
            &fix(at_m(2_000.0), 1),
        );
        let events = state.evaluate(&[zone("A", 300.0), zone("B", 600.0)], &fix(0.0, 2));
        let names: Vec<&str> = events.iter().map(|e| e.zone.as_str()).collect();
        assert_eq!(names, vec!["A", "B"]);
        assert!(events.iter().all(|e| e.entered));
    }

    #[test]
    fn removed_zone_is_forgotten_without_an_event() {
        let mut state = GeofenceState::default();
        state.evaluate(&[zone("A", 300.0)], &fix(0.0, 1));
        assert!(state.evaluate(&[], &fix(0.0, 2)).is_empty());
        assert!(!state.inside.contains("A"));
    }

    #[test]
    fn invalid_zone_is_ignored() {
        let mut state = GeofenceState::default();
        let events = state.evaluate(&[zone("Rusak", 0.0)], &fix(0.0, 1));
        assert!(events.is_empty());
        assert!(!state.inside.contains("Rusak"));
    }

    #[test]
    fn state_round_trips_through_json() {
        let evaluator = GeofenceEvaluator::new();
        evaluator.evaluate(vec![zone("Rumah", 500.0)], fix(0.0, 1));
        let json = evaluator.state_json();
        let restored = GeofenceEvaluator::new();
        restored.load_state_json(json).unwrap();
        // State yang dimuat tidak melakukan seed ulang: keluar langsung terdeteksi.
        let events = restored.evaluate(vec![zone("Rumah", 500.0)], fix(at_m(900.0), 2));
        assert_eq!(events.len(), 1);
        assert!(!events[0].entered);
    }

    #[test]
    fn bad_state_json_keeps_the_old_state() {
        let evaluator = GeofenceEvaluator::new();
        evaluator.evaluate(vec![zone("Rumah", 500.0)], fix(0.0, 1));
        assert_eq!(
            evaluator.load_state_json("bukan json".into()),
            Err(LocationError::InvalidState)
        );
        let events = evaluator.evaluate(vec![zone("Rumah", 500.0)], fix(at_m(900.0), 2));
        assert_eq!(events.len(), 1);
    }
}
