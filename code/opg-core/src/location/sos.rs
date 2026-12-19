//! Batas laju SOS dan teks SMS cadangan.

/// Jeda minimum antar SOS, dalam milidetik.
pub const SOS_COOLDOWN_MS: u64 = 60_000;
/// Batas satu segmen SMS GSM-7.
pub const SMS_MAX_CHARS: usize = 70;
const MAX_NAME_CHARS: usize = 30;

/// True bila SOS baru boleh dikirim. `last_ms = 0` berarti belum ada SOS.
#[uniffi::export]
pub fn sos_allowed(last_ms: u64, now_ms: u64) -> bool {
    last_ms == 0 || now_ms.saturating_sub(last_ms) >= SOS_COOLDOWN_MS
}

/// Teks SMS cadangan: singkat, tanpa koordinat, maksimal 70 karakter.
///
/// `time_label` diformat platform (waktu lokal), misalnya `14:05`.
#[uniffi::export]
pub fn sms_text(device_name: String, time_label: String) -> String {
    let name: String = device_name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(MAX_NAME_CHARS)
        .collect();
    let name = if name.trim().is_empty() {
        "anak".to_string()
    } else {
        name.trim().to_string()
    };
    let time: String = time_label.trim().chars().take(5).collect();
    let text = format!("SOS dari {name} pukul {time}. Buka Pagari Saja.");
    text.chars().take(SMS_MAX_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sos_is_allowed() {
        assert!(sos_allowed(0, 1_000));
    }

    #[test]
    fn repeat_inside_the_minute_is_rejected() {
        assert!(!sos_allowed(10_000, 69_999));
        assert!(sos_allowed(10_000, 70_000));
    }

    #[test]
    fn clock_going_back_does_not_unlock() {
        assert!(!sos_allowed(10_000, 5_000));
    }

    #[test]
    fn sms_is_short_and_has_no_coordinates() {
        let text = sms_text("Xiaomi Redmi anak".into(), "14:05".into());
        assert_eq!(
            text,
            "SOS dari Xiaomi Redmi anak pukul 14:05. Buka Pagari Saja."
        );
        assert!(text.chars().count() <= SMS_MAX_CHARS);
    }

    #[test]
    fn long_or_odd_names_still_fit_one_segment() {
        let text = sms_text(format!("{} 🚨 anak", "A".repeat(80)), "23:59".into());
        assert!(text.chars().count() <= SMS_MAX_CHARS);
        assert!(text.is_ascii());
        assert!(text.starts_with("SOS dari "));
    }

    #[test]
    fn empty_name_falls_back() {
        assert!(sms_text("   ".into(), "00:00".into()).starts_with("SOS dari anak"));
    }
}
