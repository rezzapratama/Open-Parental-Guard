//! Jarak di permukaan bumi dan pencarian zona.

use crate::location::model::{LocationFix, Zone};

/// Radius rata-rata bumi dalam meter (IUGG).
const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// Jarak lingkaran besar antara dua titik, dalam meter.
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (phi1, phi2) = (lat1.to_radians(), lat2.to_radians());
    let dphi = (lat2 - lat1).to_radians();
    let dlambda = (lon2 - lon1).to_radians();
    let a = (dphi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (dlambda / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.sqrt().asin()
}

/// Nama zona valid yang memuat titik, urut alfabetis.
pub fn zones_containing(zones: &[Zone], fix: &LocationFix) -> Vec<String> {
    let mut inside: Vec<String> = zones
        .iter()
        .filter(|zone| zone.validate().is_ok())
        .filter(|zone| haversine_m(zone.lat, zone.lon, fix.lat, fix.lon) <= zone.radius_m)
        .map(|zone| zone.name.trim().to_string())
        .collect();
    inside.sort();
    inside.dedup();
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str, lat: f64, lon: f64, radius_m: f64) -> Zone {
        Zone {
            name: name.into(),
            lat,
            lon,
            radius_m,
        }
    }

    fn fix(lat: f64, lon: f64) -> LocationFix {
        LocationFix {
            lat,
            lon,
            accuracy_m: 5.0,
            time_ms: 1,
            trusted: true,
        }
    }

    #[test]
    fn distance_is_zero_at_same_point_and_symmetric() {
        assert_eq!(haversine_m(-6.2, 106.8, -6.2, 106.8), 0.0);
        let a = haversine_m(-6.2, 106.8, -6.9, 107.6);
        let b = haversine_m(-6.9, 107.6, -6.2, 106.8);
        assert!((a - b).abs() < 1e-9);
    }

    #[test]
    fn one_degree_of_latitude_is_about_111_km() {
        let d = haversine_m(0.0, 0.0, 1.0, 0.0);
        assert!((d - 111_195.0).abs() < 50.0, "{d}");
    }

    #[test]
    fn containing_zones_are_sorted_and_invalid_ones_skipped() {
        let zones = vec![
            zone("B", -6.2, 106.8, 500.0),
            zone("A", -6.2, 106.8, 500.0),
            zone("Jauh", -6.9, 107.6, 500.0),
            zone("Rusak", -6.2, 106.8, 0.0),
        ];
        assert_eq!(zones_containing(&zones, &fix(-6.2, 106.8)), vec!["A", "B"]);
    }
}
