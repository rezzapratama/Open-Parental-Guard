//! Parser dan validasi ketat untuk payload aturan.

use crate::policy::model::{DowntimeSchedule, FamilyRules, PolicyError};
use serde_json::{Map, Value};

/// Delapan kunci yang dikenal payload `/rules`, dalam urutan wire.
pub const RULES_KEYS: [&str; 8] = [
    "blocked_packages",
    "time_limits",
    "blocked_domains",
    "keywords",
    "call_rules",
    "capabilities",
    "downtime",
    "always_allowed",
];

/// Periksa rentang menit dan jendela tidak kosong untuk setiap jadwal.
#[uniffi::export]
pub fn validate_downtime(schedules: &[DowntimeSchedule]) -> Result<(), PolicyError> {
    for schedule in schedules {
        if schedule.start_minute > 1439
            || schedule.end_minute > 1439
            || schedule.start_minute == schedule.end_minute
        {
            return Err(PolicyError::InvalidSchedule);
        }
    }
    Ok(())
}

/// Parse payload aturan. Kesalahan apa pun menolak seluruh payload.
#[uniffi::export]
pub fn parse_rules_json(json: &str) -> Result<FamilyRules, PolicyError> {
    let value: Value = serde_json::from_str(json).map_err(|_| PolicyError::MalformedJson)?;
    let Value::Object(object) = value else {
        return Err(PolicyError::InvalidShape);
    };
    if !RULES_KEYS.iter().any(|key| object.contains_key(*key)) {
        return Err(PolicyError::InvalidShape);
    }
    validate_object(&object)?;

    let rules: FamilyRules =
        serde_json::from_value(Value::Object(object)).map_err(|_| PolicyError::InvalidShape)?;
    validate_downtime(&rules.downtime)?;
    Ok(rules)
}

fn validate_object(object: &Map<String, Value>) -> Result<(), PolicyError> {
    for key in [
        "blocked_packages",
        "blocked_domains",
        "keywords",
        "always_allowed",
    ] {
        if let Some(value) = object.get(key) {
            expect_string_array(value)?;
        }
    }

    if let Some(value) = object.get("time_limits") {
        let limits = value.as_object().ok_or(PolicyError::InvalidShape)?;
        for limit in limits.values() {
            if !limit.is_number() {
                return Err(PolicyError::InvalidShape);
            }
            match limit.as_u64() {
                Some(minutes) if minutes <= u32::MAX as u64 => {}
                _ => return Err(PolicyError::InvalidValue),
            }
        }
    }

    if let Some(value) = object.get("call_rules") {
        let call = value.as_object().ok_or(PolicyError::InvalidShape)?;
        for key in ["blocked", "allowed"] {
            if let Some(value) = call.get(key) {
                expect_string_array(value)?;
            }
        }
        if let Some(value) = call.get("allowed_only") {
            if !value.is_boolean() {
                return Err(PolicyError::InvalidShape);
            }
        }
    }

    if let Some(value) = object.get("capabilities") {
        let caps = value.as_object().ok_or(PolicyError::InvalidShape)?;
        for key in ["location", "comms", "keywords"] {
            if let Some(value) = caps.get(key) {
                if !value.is_boolean() {
                    return Err(PolicyError::InvalidShape);
                }
            }
        }
    }

    if let Some(value) = object.get("downtime") {
        let schedules = value.as_array().ok_or(PolicyError::InvalidShape)?;
        for entry in schedules {
            let schedule: DowntimeSchedule =
                serde_json::from_value(entry.clone()).map_err(|_| PolicyError::InvalidSchedule)?;
            validate_downtime(std::slice::from_ref(&schedule))?;
        }
    }

    Ok(())
}

fn expect_string_array(value: &Value) -> Result<(), PolicyError> {
    let items = value.as_array().ok_or(PolicyError::InvalidShape)?;
    if items.iter().all(Value::is_string) {
        Ok(())
    } else {
        Err(PolicyError::InvalidShape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_payload_is_valid() {
        let json = r#"{
            "blocked_packages": ["com.example.game"],
            "time_limits": {"com.example.chat": 30},
            "blocked_domains": ["example.com"],
            "keywords": ["judi"],
            "call_rules": {"blocked": ["0812"], "allowed": ["0813"], "allowed_only": false},
            "capabilities": {"location": true, "comms": false, "keywords": true}
        }"#;
        let rules = parse_rules_json(json).expect("payload lama harus valid");
        assert_eq!(rules.blocked_packages, vec!["com.example.game"]);
        assert_eq!(rules.time_limits["com.example.chat"], 30);
        assert!(rules.downtime.is_empty());
        assert!(rules.always_allowed.is_empty());
    }

    #[test]
    fn empty_object_is_rejected() {
        assert_eq!(parse_rules_json("{}"), Err(PolicyError::InvalidShape));
    }

    #[test]
    fn non_object_root_is_rejected() {
        assert_eq!(parse_rules_json("[]"), Err(PolicyError::InvalidShape));
    }

    #[test]
    fn malformed_json_is_rejected() {
        assert_eq!(
            parse_rules_json("{\"keywords\": ["),
            Err(PolicyError::MalformedJson)
        );
    }

    #[test]
    fn negative_limit_is_rejected() {
        assert_eq!(
            parse_rules_json(r#"{"time_limits": {"com.example.chat": -1}}"#),
            Err(PolicyError::InvalidValue)
        );
    }

    #[test]
    fn fractional_limit_is_rejected() {
        assert_eq!(
            parse_rules_json(r#"{"time_limits": {"com.example.chat": 1.5}}"#),
            Err(PolicyError::InvalidValue)
        );
    }

    #[test]
    fn wrong_field_type_is_rejected() {
        assert_eq!(
            parse_rules_json(r#"{"keywords": "judi"}"#),
            Err(PolicyError::InvalidShape)
        );
        assert_eq!(
            parse_rules_json(r#"{"capabilities": {"location": "yes"}}"#),
            Err(PolicyError::InvalidShape)
        );
    }

    #[test]
    fn invalid_schedule_is_rejected() {
        let json = r#"{"downtime": [{"active": true, "days": ["mon"], "start_minute": 1320, "end_minute": 1320}]}"#;
        assert_eq!(parse_rules_json(json), Err(PolicyError::InvalidSchedule));
    }

    #[test]
    fn incomplete_schedule_is_rejected() {
        let json = r#"{"downtime": [{"active": true, "days": ["mon"], "start_minute": 1320}]}"#;
        assert_eq!(parse_rules_json(json), Err(PolicyError::InvalidSchedule));
    }

    #[test]
    fn valid_downtime_is_accepted() {
        let json = r#"{"downtime": [{"active": true, "days": ["mon", "tue"], "start_minute": 1320, "end_minute": 360}]}"#;
        let rules = parse_rules_json(json).expect("jadwal lewat tengah malam harus valid");
        assert_eq!(rules.downtime.len(), 1);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let json = r#"{"keywords": ["judi"], "future_key": {"whatever": true}}"#;
        let rules = parse_rules_json(json).expect("kunci asing harus diabaikan");
        assert_eq!(rules.keywords, vec!["judi"]);
    }
}
