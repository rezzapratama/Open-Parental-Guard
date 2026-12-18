//! Keputusan aplikasi dan jadwal downtime.

use crate::policy::model::{AppAction, AppDecision, DecisionReason, DowntimeSchedule, Weekday};
use crate::policy::State;

/// Peringatan muncul saat sisa waktu harian tinggal 5 menit atau kurang.
pub const WARNING_BEFORE_LIMIT_MS: u64 = 5 * 60 * 1000;

impl State {
    /// Sisa waktu harian dalam milidetik, jika paket punya batas.
    pub fn limit_remaining_ms(&self, package: &str, used_ms_today: u64) -> Option<u64> {
        self.rules.time_limits.get(package).map(|limit| {
            u64::from(*limit)
                .saturating_mul(60_000)
                .saturating_sub(used_ms_today)
        })
    }

    /// Peringatan perlu saat sisa waktu 5 menit atau kurang, tetapi belum habis.
    pub fn warning_due(&self, package: &str, used_ms_today: u64) -> bool {
        matches!(
            self.limit_remaining_ms(package, used_ms_today),
            Some(remaining) if remaining > 0 && remaining <= WARNING_BEFORE_LIMIT_MS
        )
    }

    /// true jika ada pengecualian aktif untuk paket ini, dari aturan atau runtime.
    pub fn has_active_exception(&self, package: &str, now_ms: u64) -> bool {
        self.exceptions
            .iter()
            .chain(self.rules.app_exceptions.iter())
            .any(|e| e.package == package && e.is_active(now_ms))
    }

    /// Buang pengecualian yang sudah kedaluwarsa.
    pub fn prune_exceptions(&mut self, now_ms: u64) {
        self.exceptions.retain(|e| e.expires_at_ms > now_ms);
    }

    /// Seperti `decide_app`, tetapi pengecualian aktif melewati batas waktu dan
    /// downtime. Paket yang diblokir total tetap ditutup.
    pub fn decide_app_at(
        &mut self,
        package: &str,
        used_ms_today: u64,
        local_minute: u32,
        weekday: Weekday,
        monotonic_ms: u64,
        now_ms: u64,
    ) -> AppDecision {
        self.prune_exceptions(now_ms);
        let base = self.decide_app(package, used_ms_today, local_minute, weekday, monotonic_ms);
        if base.reason != DecisionReason::BlockedPackage
            && self.has_active_exception(package, now_ms)
        {
            return decision(AppAction::Allow, DecisionReason::Allowed);
        }
        base
    }

    /// Urutan: blokir paket, batas waktu, downtime, selalu-diizinkan.
    pub fn decide_app(
        &mut self,
        package: &str,
        used_ms_today: u64,
        local_minute: u32,
        weekday: Weekday,
        monotonic_ms: u64,
    ) -> AppDecision {
        if self.rules.blocked_packages.iter().any(|p| p == package) {
            return decision(AppAction::Close, DecisionReason::BlockedPackage);
        }

        if let Some(limit) = self.rules.time_limits.get(package) {
            if used_ms_today >= u64::from(*limit).saturating_mul(60_000) {
                return decision(AppAction::Close, DecisionReason::TimeLimitExceeded);
            }
        }

        if let Some(until) = self.downtime_latch {
            if monotonic_ms >= until {
                self.downtime_latch = None;
            }
        }
        let remaining = active_remaining(&self.rules.downtime, local_minute, weekday);
        let latched = self.downtime_latch.is_some();

        if remaining.is_none() && !latched {
            return decision(AppAction::Allow, DecisionReason::Allowed);
        }
        if self.rules.always_allowed.iter().any(|p| p == package) {
            return decision(AppAction::Allow, DecisionReason::Allowed);
        }
        if let Some(minutes) = remaining {
            let until = monotonic_ms.saturating_add(u64::from(minutes).saturating_mul(60_000));
            self.downtime_latch = Some(until);
        }
        decision(AppAction::Close, DecisionReason::Downtime)
    }
}

fn decision(action: AppAction, reason: DecisionReason) -> AppDecision {
    AppDecision { action, reason }
}

fn weekday_index(day: Weekday) -> usize {
    match day {
        Weekday::Mon => 0,
        Weekday::Tue => 1,
        Weekday::Wed => 2,
        Weekday::Thu => 3,
        Weekday::Fri => 4,
        Weekday::Sat => 5,
        Weekday::Sun => 6,
    }
}

fn weekday_from_index(index: usize) -> Weekday {
    match index % 7 {
        0 => Weekday::Mon,
        1 => Weekday::Tue,
        2 => Weekday::Wed,
        3 => Weekday::Thu,
        4 => Weekday::Fri,
        5 => Weekday::Sat,
        _ => Weekday::Sun,
    }
}

/// Sisa menit sampai blokir downtime berakhir, bila sedang aktif.
///
/// Jendela `[start, end)`. Hari adalah hari mulai. Jadwal beririsan dihitung
/// satu blokir dengan akhir terjauh.
fn active_remaining(schedules: &[DowntimeSchedule], minute: u32, weekday: Weekday) -> Option<u32> {
    if minute > 1439 {
        return None;
    }
    let today = weekday_index(weekday);
    let yesterday = weekday_from_index((today + 6) % 7);
    let mut best: Option<u32> = None;
    for schedule in schedules {
        if !schedule.active || schedule.days.is_empty() {
            continue;
        }
        if schedule.start_minute == schedule.end_minute {
            continue;
        }
        let active = if schedule.start_minute < schedule.end_minute {
            schedule.days.contains(&weekday)
                && schedule.start_minute <= minute
                && minute < schedule.end_minute
        } else {
            (schedule.days.contains(&weekday) && minute >= schedule.start_minute)
                || (schedule.days.contains(&yesterday) && minute < schedule.end_minute)
        };
        if !active {
            continue;
        }
        let remaining = if schedule.end_minute > minute {
            schedule.end_minute - minute
        } else {
            schedule.end_minute + 1440 - minute
        };
        best = Some(best.map_or(remaining, |current| current.max(remaining)));
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyEngine;

    fn engine(rules: &str) -> std::sync::Arc<PolicyEngine> {
        let engine = PolicyEngine::new();
        engine
            .replace_rules_json(rules.to_string())
            .expect("payload uji harus valid");
        engine
    }

    fn app(
        engine: &PolicyEngine,
        package: &str,
        used: u64,
        minute: u32,
        day: Weekday,
        mono: u64,
    ) -> AppDecision {
        engine.decide_app(package.to_string(), used, minute, day, mono)
    }

    fn app_at(
        engine: &PolicyEngine,
        package: &str,
        used: u64,
        minute: u32,
        day: Weekday,
        mono: u64,
        now: u64,
    ) -> AppDecision {
        engine.decide_app_at(package.to_string(), used, minute, day, mono, now)
    }

    #[test]
    fn warning_shows_only_in_last_five_minutes() {
        let e = engine(r#"{"time_limits":{"com.game":30}}"#);
        assert!(!e.warning_due("com.game".into(), 0));
        assert!(!e.warning_due("com.game".into(), 25 * 60_000 - 1));
        assert!(e.warning_due("com.game".into(), 25 * 60_000));
        assert!(e.warning_due("com.game".into(), 30 * 60_000 - 1));
        // Sudah habis: bukan peringatan, tetapi blokir.
        assert!(!e.warning_due("com.game".into(), 30 * 60_000));
        // Tanpa batas: tidak ada peringatan.
        assert!(!e.warning_due("com.lain".into(), 0));
    }

    #[test]
    fn exception_allows_limit_but_not_blocked_package() {
        let e = engine(
            r#"{"blocked_packages":["com.block"],"time_limits":{"com.game":1,"com.block":1}}"#,
        );
        assert_eq!(
            app_at(&e, "com.game", 60_000, 0, Weekday::Mon, 0, 1_000).action,
            AppAction::Close
        );
        e.grant_exception("com.game".into(), 1_000, 60_000).unwrap();
        assert!(e.has_exception("com.game".into(), 2_000));
        assert_eq!(
            app_at(&e, "com.game", 60_000, 0, Weekday::Mon, 0, 2_000).action,
            AppAction::Allow
        );

        e.grant_exception("com.block".into(), 1_000, 60_000)
            .unwrap();
        let blocked = app_at(&e, "com.block", 0, 0, Weekday::Mon, 0, 2_000);
        assert_eq!(blocked.reason, DecisionReason::BlockedPackage);
    }

    #[test]
    fn exception_expires_and_bad_duration_is_rejected() {
        let e = engine(r#"{"time_limits":{"com.game":1}}"#);
        assert_eq!(
            e.grant_exception("com.game".into(), 0, 0),
            Err(crate::policy::model::PolicyError::InvalidException)
        );
        e.grant_exception("com.game".into(), 1_000, 1_000).unwrap();
        assert!(e.has_exception("com.game".into(), 1_500));
        assert!(!e.has_exception("com.game".into(), 2_000));
        assert_eq!(
            app_at(&e, "com.game", 60_000, 0, Weekday::Mon, 0, 2_000).action,
            AppAction::Close
        );
    }

    #[test]
    fn blocked_package_always_closes() {
        let e = engine(
            r#"{"blocked_packages":["com.game"],"always_allowed":["com.game"],"downtime":[{"active":true,"days":["mon"],"start_minute":0,"end_minute":1439}]}"#,
        );
        let d = app(&e, "com.game", 0, 60, Weekday::Mon, 0);
        assert_eq!(d.action, AppAction::Close);
        assert_eq!(d.reason, DecisionReason::BlockedPackage);
    }

    #[test]
    fn zero_limit_closes_at_zero_usage() {
        let e = engine(r#"{"time_limits":{"com.game":0}}"#);
        let d = app(&e, "com.game", 0, 0, Weekday::Mon, 0);
        assert_eq!(d.action, AppAction::Close);
        assert_eq!(d.reason, DecisionReason::TimeLimitExceeded);
    }

    #[test]
    fn limit_boundary_is_exact() {
        let e = engine(r#"{"time_limits":{"com.game":30}}"#);
        assert_eq!(
            app(&e, "com.game", 1_799_999, 0, Weekday::Mon, 0).action,
            AppAction::Allow
        );
        assert_eq!(
            app(&e, "com.game", 1_800_000, 0, Weekday::Mon, 0).action,
            AppAction::Close
        );
        assert_eq!(
            app(&e, "com.game", 1_800_001, 0, Weekday::Mon, 0).action,
            AppAction::Close
        );
    }

    #[test]
    fn downtime_closes_but_always_allowed_is_exempt() {
        let e = engine(
            r#"{"always_allowed":["com.school"],"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":1380}]}"#,
        );
        let blocked = app(&e, "com.game", 0, 1330, Weekday::Mon, 0);
        assert_eq!(blocked.action, AppAction::Close);
        assert_eq!(blocked.reason, DecisionReason::Downtime);
        assert_eq!(
            app(&e, "com.school", 0, 1330, Weekday::Mon, 0).action,
            AppAction::Allow
        );
    }

    #[test]
    fn midnight_crossing_window_uses_start_day() {
        let rules =
            r#"{"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":360}]}"#;
        assert_eq!(
            app(&engine(rules), "com.x", 0, 1380, Weekday::Mon, 0).reason,
            DecisionReason::Downtime
        );
        assert_eq!(
            app(&engine(rules), "com.x", 0, 300, Weekday::Tue, 0).reason,
            DecisionReason::Downtime
        );
        assert_eq!(
            app(&engine(rules), "com.x", 0, 360, Weekday::Tue, 0).reason,
            DecisionReason::Allowed
        );
        assert_eq!(
            app(&engine(rules), "com.x", 0, 1319, Weekday::Mon, 0).reason,
            DecisionReason::Allowed
        );
    }

    #[test]
    fn inactive_schedule_and_empty_days_never_apply() {
        let e = engine(
            r#"{"downtime":[{"active":false,"days":["mon"],"start_minute":0,"end_minute":1439},{"active":true,"days":[],"start_minute":0,"end_minute":1439}]}"#,
        );
        assert_eq!(
            app(&e, "com.x", 0, 60, Weekday::Mon, 0).reason,
            DecisionReason::Allowed
        );
    }

    #[test]
    fn overlapping_windows_are_one_block_with_the_farthest_end() {
        let e = engine(
            r#"{"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":1380},{"active":true,"days":["mon"],"start_minute":1350,"end_minute":1410}]}"#,
        );
        assert_eq!(
            app(&e, "com.x", 0, 1365, Weekday::Mon, 1_000).reason,
            DecisionReason::Downtime
        );
        // 1410 - 1365 = 45 menit lagi.
        assert_eq!(e.lock().downtime_latch, Some(1_000 + 45 * 60_000));
    }

    #[test]
    fn latch_holds_after_the_local_clock_leaves_the_window() {
        let e = engine(
            r#"{"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":1380}]}"#,
        );
        let t = 1_000_000u64;
        assert_eq!(
            app(&e, "com.x", 0, 1325, Weekday::Mon, t).reason,
            DecisionReason::Downtime
        );
        let until = t + 55 * 60_000;
        assert_eq!(e.lock().downtime_latch, Some(until));
        // Jam lokal mundur ke luar jadwal, waktu monotonik belum lewat.
        assert_eq!(
            app(&e, "com.x", 0, 5, Weekday::Mon, until - 1).reason,
            DecisionReason::Downtime
        );
        // Waktu monotonik lewat: jadwal lokal dipakai lagi.
        assert_eq!(
            app(&e, "com.x", 0, 5, Weekday::Mon, until).reason,
            DecisionReason::Allowed
        );
        assert_eq!(e.lock().downtime_latch, None);
    }

    #[test]
    fn out_of_range_minute_does_not_panic_and_keeps_latch() {
        let e = engine(
            r#"{"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":1380}]}"#,
        );
        let t = 5_000u64;
        assert_eq!(
            app(&e, "com.x", 0, 1330, Weekday::Mon, t).reason,
            DecisionReason::Downtime
        );
        assert_eq!(
            app(&e, "com.x", 0, 1440, Weekday::Mon, t + 1).reason,
            DecisionReason::Downtime
        );
        assert_eq!(
            app(&e, "com.x", 0, 1440, Weekday::Mon, t + 60 * 60_000).reason,
            DecisionReason::Allowed
        );
    }

    #[test]
    fn rule_replacement_clears_the_latch() {
        let e = engine(
            r#"{"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":1380}]}"#,
        );
        app(&e, "com.x", 0, 1330, Weekday::Mon, 0);
        assert!(e.lock().downtime_latch.is_some());
        e.replace_rules_json(r#"{"keywords":["judi"]}"#.into())
            .expect("payload valid");
        assert_eq!(e.lock().downtime_latch, None);
    }

    #[test]
    fn decide_app_stays_under_five_ms() {
        let e = engine(
            r#"{"blocked_packages":["com.game"],"time_limits":{"com.chat":30,"com.social":60},"downtime":[{"active":true,"days":["mon"],"start_minute":1320,"end_minute":360}],"always_allowed":["com.school"]}"#,
        );
        let rounds = 1_000u32;
        let start = std::time::Instant::now();
        for i in 0..rounds {
            let minute = i % 1440;
            let _ = app(&e, "com.chat", 60_000, minute, Weekday::Mon, u64::from(i));
            let _ = app(&e, "com.school", 0, minute, Weekday::Mon, u64::from(i));
        }
        let per_call = start.elapsed() / (rounds * 2);
        println!("SC-002: rata-rata {per_call:?} per keputusan");
        assert!(
            per_call < std::time::Duration::from_millis(5),
            "SC-002 gagal: rata-rata {per_call:?} per keputusan"
        );
    }
}
