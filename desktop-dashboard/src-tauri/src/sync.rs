use crate::pairing::SharedPairingState;
use opg_core::policy::model::{DowntimeSchedule, EnforcementFailure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const EARTH_RADIUS_M: f64 = 6_371_000.0;
const MAX_GEOFENCE_EVENTS: usize = 200;
const MINUTES_PER_DAY: u64 = 1440;
/// Per device, per log (calls, SMS); and for keyword alerts, across devices.
const MAX_LOG_ENTRIES: usize = 500;
/// Keyword alerts from one push shown one by one; the rest as one summary line.
const MAX_NOTIFIED_ALERTS: usize = 3;

/// One device's trailing-7-day activity: package -> total foreground ms over the week.
pub type WeeklyUsage = HashMap<String, u64>;

/// A device location fix, as the agent reports it in /status.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Location {
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub accuracy_m: f64,
    /// Fix time, unix seconds (device clock).
    #[serde(default)]
    pub time: u64,
}

/// Incoming-call rules the phones enforce (the agent's CallGuardService). Numbers are
/// kept as the parent typed them; the phone compares their digits.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CallRules {
    pub blocked: Vec<String>,
    pub allowed: Vec<String>,
    /// Only `allowed` numbers may ring; hidden numbers are rejected too.
    pub allowed_only: bool,
}

/// Sensitive monitoring the parent has switched on (sec2). Each is off until the parent
/// confirms its disclosure in the dashboard. The phone collects nothing for an off one and
/// lists the on ones in a notice the child always sees.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Capabilities {
    pub location: bool,
    /// Call log, SMS log (never message text) and contacts.
    pub comms: bool,
    pub keywords: bool,
}

/// A circular geofence the parent defines on the dashboard; identified by name.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Zone {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GeofenceEvent {
    pub token: String,
    pub zone: String,
    /// true = entered the zone, false = left it.
    pub entered: bool,
    pub timestamp: u64,
}

/// One call-log row as the agent reports it: who, when, how long. Never audio.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CallEntry {
    pub number: String,
    /// The contact name the phone cached for the number; empty if unknown.
    #[serde(default)]
    pub name: String,
    /// incoming, outgoing, missed, rejected, blocked, voicemail or other.
    pub kind: String,
    pub time_ms: u64,
    #[serde(default)]
    pub duration_s: u64,
}

/// One SMS row. There is no field for message text: serde drops one if sent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SmsEntry {
    pub address: String,
    /// received or sent.
    pub kind: String,
    pub time_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Contact {
    pub name: String,
    pub number: String,
}

/// A device's call log, SMS log and contact list.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Comms {
    #[serde(default)]
    pub calls: Vec<CallEntry>,
    #[serde(default)]
    pub sms: Vec<SmsEntry>,
    #[serde(default)]
    pub contacts: Vec<Contact>,
}

/// A watched word the phone found. There is no field for the text around it:
/// serde drops one if sent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct KeywordAlert {
    /// The device it came from. Overwritten with the pushing device's token on
    /// receipt, so a phone can't file alerts under another device.
    #[serde(default)]
    pub token: String,
    pub keyword: String,
    /// typed, seen, sms-received or sms-sent.
    pub kind: String,
    /// Package the word was typed or seen in; empty for an SMS.
    #[serde(default)]
    pub app: String,
    /// The SMS sender or recipient; empty otherwise.
    #[serde(default)]
    pub address: String,
    pub time_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct DeviceStatus {
    pub token: String,
    pub foreground_package: String,
    pub timestamp: u64,
    pub usage_today_ms: u64,
    #[serde(default)]
    pub location: Option<Location>,
    /// Zones the device is inside, computed by the dashboard from `location`.
    #[serde(default)]
    pub zones: Vec<String>,
    /// "accessibility", "device_owner" or "device_owner_inactive"; empty from older agents.
    #[serde(default)]
    pub enforcement_tier: String,
    /// Whether the agent's Accessibility service is on; None from older agents.
    #[serde(default)]
    pub accessibility_on: Option<bool>,
    /// Apps the Device Owner tier keeps suspended (blocked, past their limit, or limited
    /// while Accessibility is off).
    #[serde(default)]
    pub paused_packages: Vec<String>,
    /// What the agent could not enforce; the latest push replaces it.
    #[serde(default)]
    pub enforcement_failures: Vec<EnforcementFailure>,
}

pub struct SyncState {
    pub blocked_packages: Vec<String>,
    rules_file: PathBuf,
    /// Domains (and their subdomains) to block in-browser; its own file, like rules.json.
    pub blocked_domains: Vec<String>,
    domains_file: PathBuf,
    /// Package -> allowed minutes of foreground use per day. Persisted in its own
    /// file so the existing rules.json (a plain string array) stays unchanged.
    pub time_limits: HashMap<String, u64>,
    time_limits_file: PathBuf,
    /// Last-known status per device, keyed by pairing token. Not persisted:
    /// it's a live snapshot, stale on restart is fine.
    pub statuses: HashMap<String, DeviceStatus>,
    /// Weekly per-app usage per device (token -> WeeklyUsage). Persisted so the
    /// report survives a dashboard restart even while the phone is offline; the
    /// agent re-pushes the full 7-day snapshot on every status sync.
    pub weekly_usage: HashMap<String, WeeklyUsage>,
    weekly_usage_file: PathBuf,
    pub zones: Vec<Zone>,
    zones_file: PathBuf,
    /// Zone names each device was last seen inside; drives enter/exit events.
    /// shortcut: not persisted, so the first sighting after a dashboard restart
    /// re-seeds it silently (no events); persist it if restarts must not miss a transition.
    presence: HashMap<String, HashSet<String>>,
    pub geofence_events: Vec<GeofenceEvent>,
    events_file: PathBuf,
    /// Call/SMS log and contacts per device (token -> Comms), persisted. The logs
    /// are merged rather than replaced, so a call deleted on the phone stays visible.
    pub comms: HashMap<String, Comms>,
    comms_file: PathBuf,
    /// Words and phrases the phones alert on (matched on the phone, whole words).
    pub keywords: Vec<String>,
    keywords_file: PathBuf,
    /// Keyword alerts from all devices, newest first, persisted.
    pub keyword_alerts: Vec<KeywordAlert>,
    keyword_alerts_file: PathBuf,
    pub call_rules: CallRules,
    call_rules_file: PathBuf,
    pub capabilities: Capabilities,
    capabilities_file: PathBuf,
    /// Daily windows when most apps are blocked; the shared engine validates each one.
    pub downtime: Vec<DowntimeSchedule>,
    downtime_file: PathBuf,
    /// Packages exempt from downtime only (never from blocks or time limits).
    pub always_allowed: Vec<String>,
    always_allowed_file: PathBuf,
    /// True when a file that feeds /rules exists but cannot be read. /rules then answers
    /// 503, so the phone keeps its last rules instead of lifting every limit.
    rules_corrupt: bool,
}

/// Saves a parent's change, and only then keeps it: what the phones are sent must
/// survive a restart, and a failed save leaves the old rules both on disk and in force.
fn save_then_keep<T: Serialize>(path: &Path, value: T, field: &mut T) -> Result<(), String> {
    crate::persist::save_json(path, &value)
        .map_err(|_| "Could not save the change. Check the disk and try again.")?;
    *field = value;
    Ok(())
}

impl SyncState {
    pub fn set_blocked_packages(&mut self, packages: Vec<String>) -> Result<(), String> {
        save_then_keep(&self.rules_file, packages, &mut self.blocked_packages)
    }

    pub fn set_blocked_domains(&mut self, domains: Vec<String>) -> Result<(), String> {
        save_then_keep(&self.domains_file, domains, &mut self.blocked_domains)
    }

    /// A limit over a day's 1440 minutes would also overflow the phone's Int.
    pub fn set_time_limits(&mut self, limits: HashMap<String, u64>) -> Result<(), String> {
        if limits.values().any(|&m| m > MINUTES_PER_DAY) {
            return Err(format!(
                "A daily limit can be at most {MINUTES_PER_DAY} minutes."
            ));
        }
        save_then_keep(&self.time_limits_file, limits, &mut self.time_limits)
    }

    pub fn set_keywords(&mut self, keywords: Vec<String>) -> Result<(), String> {
        save_then_keep(&self.keywords_file, keywords, &mut self.keywords)
    }

    /// Turns one capability on or off by name; an unknown name changes nothing.
    pub fn set_capability(&mut self, name: &str, enabled: bool) -> Result<(), String> {
        let mut caps = self.capabilities.clone();
        let flag = match name {
            "location" => &mut caps.location,
            "comms" => &mut caps.comms,
            "keywords" => &mut caps.keywords,
            _ => return Err(format!("unknown capability: {name}")),
        };
        *flag = enabled;
        save_then_keep(&self.capabilities_file, caps, &mut self.capabilities)
    }

    pub fn set_call_rules(&mut self, rules: CallRules) -> Result<(), String> {
        save_then_keep(&self.call_rules_file, rules, &mut self.call_rules)
    }

    /// Validates with the same engine the phone uses before saving.
    pub fn set_downtime(&mut self, downtime: Vec<DowntimeSchedule>) -> Result<(), String> {
        opg_core::policy::parse::validate_downtime(&downtime).map_err(|_| {
            "Invalid downtime schedule. Check the minutes and try again.".to_string()
        })?;
        save_then_keep(&self.downtime_file, downtime, &mut self.downtime)
    }

    pub fn set_always_allowed(&mut self, packages: Vec<String>) -> Result<(), String> {
        save_then_keep(
            &self.always_allowed_file,
            packages,
            &mut self.always_allowed,
        )
    }

    pub fn set_weekly_usage(&mut self, token: String, usage: WeeklyUsage) {
        self.weekly_usage.insert(token, usage);
        let _ = crate::persist::save_json_compact(&self.weekly_usage_file, &self.weekly_usage);
    }

    pub fn set_zones(&mut self, zones: Vec<Zone>) -> Result<(), String> {
        let names: HashSet<String> = zones.iter().map(|z| z.name.clone()).collect();
        save_then_keep(&self.zones_file, zones, &mut self.zones)?;
        // A deleted zone must not later produce a spurious "left" event.
        for inside in self.presence.values_mut() {
            inside.retain(|n| names.contains(n));
        }
        Ok(())
    }

    /// Updates a device's zone presence from a new fix and logs enter/exit
    /// events. Returns the zones it is now inside (sorted) and the events this
    /// fix produced.
    /// shortcut: evaluated once per status push (~30 s), so a visit shorter than
    /// that, or one made while the device was offline, logs nothing; evaluate on
    /// the agent and sync buffered events if short visits must be caught.
    pub fn record_location(
        &mut self,
        token: &str,
        loc: &Location,
        now: u64,
    ) -> (Vec<String>, Vec<GeofenceEvent>) {
        let inside = zones_containing(&self.zones, loc);
        // The first sighting since start-up only seeds presence: nothing to diff against.
        let events: Vec<GeofenceEvent> = self
            .presence
            .get(token)
            .map(|prev| transitions(prev, &inside))
            .unwrap_or_default()
            .into_iter()
            .map(|(zone, entered)| GeofenceEvent {
                token: token.to_string(),
                zone,
                entered,
                timestamp: now,
            })
            .collect();
        if !events.is_empty() {
            self.geofence_events.extend(events.iter().cloned());
            let excess = self
                .geofence_events
                .len()
                .saturating_sub(MAX_GEOFENCE_EVENTS);
            self.geofence_events.drain(..excess);
            let _ = crate::persist::save_json_compact(&self.events_file, &self.geofence_events);
        }
        let mut names: Vec<String> = inside.iter().cloned().collect();
        names.sort();
        self.presence.insert(token.to_string(), inside);
        (names, events)
    }

    /// Merges a device's pushed call and SMS logs into its stored ones, and
    /// replaces its contacts unless the push has none (contacts not granted).
    pub fn record_comms(&mut self, token: &str, pushed: Comms) {
        let stored = self.comms.entry(token.to_string()).or_default();
        // The key is identity, not just time+sender: two rows at the same millisecond
        // stay apart when the kind (or a call's duration) differs.
        merge_log(&mut stored.calls, pushed.calls, |c| {
            (
                c.time_ms,
                format!("{}|{}|{}", c.number, c.kind, c.duration_s),
            )
        });
        merge_log(&mut stored.sms, pushed.sms, |s| {
            (s.time_ms, format!("{}|{}", s.address, s.kind))
        });
        if !pushed.contacts.is_empty() {
            stored.contacts = pushed.contacts;
        }
        self.save_comms();
    }

    /// Stores a device's pushed keyword alerts and returns the ones not seen
    /// before (a push retried after a lost response repeats them), newest first.
    pub fn record_keyword_alerts(
        &mut self,
        token: &str,
        pushed: Vec<KeywordAlert>,
    ) -> Vec<KeywordAlert> {
        if pushed.is_empty() {
            return vec![];
        }
        let known: HashSet<(u64, String)> = self.keyword_alerts.iter().map(alert_key).collect();
        let pushed = pushed
            .into_iter()
            .map(|a| KeywordAlert {
                token: token.to_string(),
                ..a
            })
            .collect();
        merge_log(&mut self.keyword_alerts, pushed, alert_key);
        self.save_keyword_alerts();
        self.keyword_alerts
            .iter()
            .filter(|a| !known.contains(&alert_key(a)))
            .cloned()
            .collect()
    }

    /// Drops everything kept about an unpaired device: call/SMS log, contacts,
    /// keyword alerts, zone visits and app usage.
    pub fn forget_device_logs(&mut self, token: &str) {
        if self.comms.remove(token).is_some() {
            self.save_comms();
        }
        let before = self.keyword_alerts.len();
        self.keyword_alerts.retain(|a| a.token != token);
        if self.keyword_alerts.len() != before {
            self.save_keyword_alerts();
        }
        let before = self.geofence_events.len();
        self.geofence_events.retain(|e| e.token != token);
        if self.geofence_events.len() != before {
            let _ = crate::persist::save_json_compact(&self.events_file, &self.geofence_events);
        }
        if self.weekly_usage.remove(token).is_some() {
            let _ = crate::persist::save_json_compact(&self.weekly_usage_file, &self.weekly_usage);
        }
        self.presence.remove(token);
    }

    fn save_keyword_alerts(&self) {
        let _ = crate::persist::save_json_compact(&self.keyword_alerts_file, &self.keyword_alerts);
    }

    fn save_comms(&self) {
        let _ = crate::persist::save_json_compact(&self.comms_file, &self.comms);
    }
}

/// Adds `pushed` to `stored`, newest first, keeping at most MAX_LOG_ENTRIES.
/// Rows match on `key`; the pushed copy wins, so a contact name the phone cached
/// later replaces the stored row instead of duplicating it.
fn merge_log<T>(stored: &mut Vec<T>, pushed: Vec<T>, key: impl Fn(&T) -> (u64, String)) {
    let pushed_keys: HashSet<(u64, String)> = pushed.iter().map(&key).collect();
    stored.retain(|e| !pushed_keys.contains(&key(e)));
    stored.extend(pushed);
    stored.sort_by_cached_key(|e| std::cmp::Reverse(key(e)));
    stored.dedup_by_key(|e| key(e)); // a push may repeat a row; sorted, so repeats are adjacent
    stored.truncate(MAX_LOG_ENTRIES);
}

fn alert_key(a: &KeywordAlert) -> (u64, String) {
    (
        a.time_ms,
        format!(
            "{}|{}|{}|{}|{}",
            a.token, a.keyword, a.kind, a.app, a.address
        ),
    )
}

/// The parent-facing line for one keyword alert, e.g. `Pixel 7 typed "judi" in com.whatsapp`.
pub fn keyword_alert_line(device_name: &str, a: &KeywordAlert) -> String {
    let word = &a.keyword;
    match a.kind.as_str() {
        "typed" => format!("{device_name} typed \"{word}\" in {}", a.app),
        "seen" => format!("{device_name} saw \"{word}\" in {}", a.app),
        "sms-received" => format!(
            "{device_name} got an SMS with \"{word}\" from {}",
            a.address
        ),
        "sms-sent" => format!("{device_name} sent an SMS with \"{word}\" to {}", a.address),
        other => format!("{device_name}: \"{word}\" ({other})"),
    }
}

/// One notification per new alert, but a backlog (the phone was away for a while)
/// collapses into a summary line so it can't flood the desktop.
fn keyword_notifications(device_name: &str, new: &[KeywordAlert]) -> Vec<String> {
    let mut lines: Vec<String> = new
        .iter()
        .take(MAX_NOTIFIED_ALERTS)
        .map(|a| keyword_alert_line(device_name, a))
        .collect();
    if new.len() > MAX_NOTIFIED_ALERTS {
        lines.push(format!(
            "{device_name}: {} more keyword alerts",
            new.len() - MAX_NOTIFIED_ALERTS
        ));
    }
    lines
}

/// The parent-facing alert line for one event, e.g. "Pixel 7 entered School".
pub fn geofence_alert(device_name: &str, event: &GeofenceEvent) -> String {
    let verb = if event.entered { "entered" } else { "left" };
    format!("{device_name} {verb} {}", event.zone)
}

/// Great-circle distance in metres (haversine).
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * a.min(1.0).sqrt().asin()
}

fn zones_containing(zones: &[Zone], loc: &Location) -> HashSet<String> {
    zones
        .iter()
        .filter(|z| haversine_m(z.lat, z.lon, loc.lat, loc.lon) <= z.radius_m)
        .map(|z| z.name.clone())
        .collect()
}

/// (zone, entered) transitions from `prev` to `now`, sorted for a stable order.
fn transitions(prev: &HashSet<String>, now: &HashSet<String>) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = now
        .difference(prev)
        .map(|z| (z.clone(), true))
        .chain(prev.difference(now).map(|z| (z.clone(), false)))
        .collect();
    out.sort();
    out
}

pub type SharedSyncState = Mutex<SyncState>;

/// Loads all persisted dashboard state from `data_dir`; a missing or corrupt
/// file starts empty. File names are fixed here rather than passed in, so two
/// same-typed paths can't be swapped at the call site.
pub fn load_or_init(data_dir: &Path) -> SyncState {
    // Missing means first run (empty is correct). Unreadable means damage: report it,
    // and let the caller decide, because an empty block list would lift every limit.
    fn load<T: serde::de::DeserializeOwned + Default>(path: &Path) -> (T, bool) {
        match fs::read_to_string(path) {
            Ok(s) => match serde_json::from_str(&s) {
                Ok(value) => (value, false),
                Err(e) => {
                    eprintln!("state file {} is unreadable: {e}", path.display());
                    (T::default(), true)
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (T::default(), false),
            Err(e) => {
                eprintln!("could not read {}: {e}", path.display());
                (T::default(), true)
            }
        }
    }
    let rules_file = data_dir.join("rules.json");
    let domains_file = data_dir.join("blocked-domains.json");
    let time_limits_file = data_dir.join("time-limits.json");
    let weekly_usage_file = data_dir.join("weekly-usage.json");
    let zones_file = data_dir.join("zones.json");
    let events_file = data_dir.join("geofence-events.json");
    let comms_file = data_dir.join("comms.json");
    let keywords_file = data_dir.join("keywords.json");
    let keyword_alerts_file = data_dir.join("keyword-alerts.json");
    let call_rules_file = data_dir.join("call-rules.json");
    let capabilities_file = data_dir.join("capabilities.json");
    let downtime_file = data_dir.join("downtime.json");
    let always_allowed_file = data_dir.join("always-allowed.json");
    let mut rules_corrupt = false;
    let (blocked_packages, bad) = load(&rules_file);
    rules_corrupt |= bad;
    let (blocked_domains, bad) = load(&domains_file);
    rules_corrupt |= bad;
    let (time_limits, bad) = load(&time_limits_file);
    rules_corrupt |= bad;
    let (weekly_usage, _) = load(&weekly_usage_file);
    let (zones, _) = load(&zones_file);
    let (geofence_events, _) = load(&events_file);
    let (comms, _) = load(&comms_file);
    let (keywords, bad) = load(&keywords_file);
    rules_corrupt |= bad;
    let (keyword_alerts, _) = load(&keyword_alerts_file);
    let (call_rules, bad) = load(&call_rules_file);
    rules_corrupt |= bad;
    let (capabilities, bad) = load(&capabilities_file);
    rules_corrupt |= bad;
    let (downtime, bad) = load(&downtime_file);
    rules_corrupt |= bad;
    let (always_allowed, bad) = load(&always_allowed_file);
    rules_corrupt |= bad;
    SyncState {
        blocked_packages,
        rules_file,
        blocked_domains,
        domains_file,
        time_limits,
        time_limits_file,
        statuses: HashMap::new(),
        weekly_usage,
        weekly_usage_file,
        zones,
        zones_file,
        presence: HashMap::new(),
        geofence_events,
        events_file,
        comms,
        comms_file,
        keywords,
        keywords_file,
        keyword_alerts,
        keyword_alerts_file,
        call_rules,
        call_rules_file,
        capabilities,
        capabilities_file,
        downtime,
        downtime_file,
        always_allowed,
        always_allowed_file,
        rules_corrupt,
    }
}

/// Query-string token lookup: `/rules?token=...`. Avoids any header-parsing
/// dependency on tiny_http's Header API — everything else in this server is
/// already JSON-body or query-string based.
pub fn parse_token_from_query(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == "token" {
            Some(v.to_string())
        } else {
            None
        }
    })
}

#[derive(Serialize)]
struct RulesResponse {
    blocked_packages: Vec<String>,
    time_limits: HashMap<String, u64>,
    blocked_domains: Vec<String>,
    keywords: Vec<String>,
    call_rules: CallRules,
    capabilities: Capabilities,
    downtime: Vec<DowntimeSchedule>,
    always_allowed: Vec<String>,
}

pub fn handle_rules(sync: &SharedSyncState) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let guard = sync.lock().unwrap();
    if guard.rules_corrupt {
        // Never answer with an empty rule set: the phone keeps what it already has.
        return tiny_http::Response::from_string("state_corrupt").with_status_code(503);
    }
    tiny_http::Response::from_string(rules_json(&guard))
}

fn rules_json(s: &SyncState) -> String {
    serde_json::to_string(&RulesResponse {
        blocked_packages: s.blocked_packages.clone(),
        time_limits: s.time_limits.clone(),
        blocked_domains: s.blocked_domains.clone(),
        keywords: s.keywords.clone(),
        call_rules: s.call_rules.clone(),
        capabilities: s.capabilities.clone(),
        downtime: s.downtime.clone(),
        always_allowed: s.always_allowed.clone(),
    })
    .unwrap_or_else(|_| "{}".to_string())
}

#[derive(Deserialize)]
struct StatusRequest {
    token: String,
    foreground_package: String,
    timestamp: u64,
    #[serde(default)]
    usage_today_ms: u64,
    #[serde(default)]
    weekly_usage: WeeklyUsage,
    #[serde(default)]
    location: Option<Location>,
    /// Only on the agent's periodic comms pushes.
    #[serde(default)]
    comms: Option<Comms>,
    /// Alerts the phone raised since its last accepted push.
    #[serde(default)]
    keyword_alerts: Vec<KeywordAlert>,
    #[serde(default)]
    enforcement_tier: String,
    #[serde(default)]
    accessibility_on: Option<bool>,
    #[serde(default)]
    paused_packages: Vec<String>,
    /// Additive: older agents send nothing, which defaults to [].
    #[serde(default)]
    enforcement_failures: Vec<EnforcementFailure>,
}

/// Keeps the first entry per (code, package), in order, and caps the list.
fn clean_failures(failures: Vec<EnforcementFailure>) -> Vec<EnforcementFailure> {
    let mut seen = std::collections::HashSet::new();
    failures
        .into_iter()
        .filter(|f| seen.insert((f.code.clone(), f.package.clone())))
        .take(50)
        .collect()
}

/// The alert for the agent's Accessibility service going off, once per time it is seen off
/// (a restarted dashboard tells again): without it, blocking and limits stop, or as device
/// owner every app with a limit is paused.
pub fn accessibility_alert(
    device_name: &str,
    before: Option<bool>,
    now: Option<bool>,
    tier: &str,
) -> Option<String> {
    if now != Some(false) || before == Some(false) {
        return None;
    }
    let effect = if tier == "device_owner" {
        "Apps with a time limit are paused and website blocking is off"
    } else {
        "App blocking, time limits and website blocking are off"
    };
    Some(format!(
        "{device_name}: the agent's Accessibility service is off. {effect} until it is turned on."
    ))
}

/// sec2: drops what the parent has not turned on, so a phone still sending it
/// (an agent built before sec2) is not stored or alerted on.
fn drop_unconsented(mut req: StatusRequest, caps: &Capabilities) -> StatusRequest {
    if !caps.location {
        req.location = None;
    }
    if !caps.comms {
        req.comms = None;
    }
    if !caps.keywords {
        req.keyword_alerts.clear();
    }
    req
}

/// Stores a device's status. Also returns the geofence and keyword alert lines
/// it caused, for the caller to show once the device has its response.
pub fn handle_status(
    pairing: &SharedPairingState,
    sync: &SharedSyncState,
    body: &str,
) -> (tiny_http::Response<std::io::Cursor<Vec<u8>>>, Vec<String>) {
    match serde_json::from_str::<StatusRequest>(body) {
        Ok(req) => {
            // One sync guard from the token check to the writes, so an unpair either comes
            // first (this push is refused) or after (forget_device_logs erases it). Lock
            // order: sync, then pairing; nothing takes them the other way round.
            let mut guard = sync.lock().unwrap();
            let device_name = pairing
                .lock()
                .unwrap()
                .devices
                .iter()
                .find(|d| d.token == req.token)
                .map(|d| d.device_name.clone());
            let Some(device_name) = device_name else {
                return (
                    tiny_http::Response::from_string("unauthorized").with_status_code(401),
                    vec![],
                );
            };
            let req = drop_unconsented(req, &guard.capabilities);
            // Skip an empty snapshot (e.g. Usage Access ungranted) so we don't
            // wipe a device's stored history.
            if !req.weekly_usage.is_empty() {
                guard.set_weekly_usage(req.token.clone(), req.weekly_usage);
            }
            if let Some(comms) = req.comms {
                guard.record_comms(&req.token, comms);
            }
            let (zones, events) = req
                .location
                .as_ref()
                .map(|loc| guard.record_location(&req.token, loc, req.timestamp))
                .unwrap_or_default();
            let new_keyword_alerts = guard.record_keyword_alerts(&req.token, req.keyword_alerts);
            let was_on = guard
                .statuses
                .get(&req.token)
                .and_then(|s| s.accessibility_on);
            let alerts = events
                .iter()
                .map(|e| geofence_alert(&device_name, e))
                .chain(keyword_notifications(&device_name, &new_keyword_alerts))
                .chain(accessibility_alert(
                    &device_name,
                    was_on,
                    req.accessibility_on,
                    &req.enforcement_tier,
                ))
                .collect();
            guard.statuses.insert(
                req.token.clone(),
                DeviceStatus {
                    token: req.token,
                    foreground_package: req.foreground_package,
                    timestamp: req.timestamp,
                    usage_today_ms: req.usage_today_ms,
                    location: req.location,
                    zones,
                    enforcement_tier: req.enforcement_tier,
                    accessibility_on: req.accessibility_on,
                    paused_packages: req.paused_packages,
                    enforcement_failures: clean_failures(req.enforcement_failures),
                },
            );
            (
                tiny_http::Response::from_string("{\"status\":\"ok\"}"),
                alerts,
            )
        }
        Err(_) => (
            tiny_http::Response::from_string("bad_request").with_status_code(400),
            vec![],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_parsed_from_query() {
        assert_eq!(
            parse_token_from_query("/rules?token=abc"),
            Some("abc".to_string())
        );
        assert_eq!(
            parse_token_from_query("/rules?x=1&token=abc&y=2"),
            Some("abc".to_string())
        );
    }

    #[test]
    fn missing_token_is_none() {
        assert_eq!(parse_token_from_query("/rules"), None);
        assert_eq!(parse_token_from_query("/rules?x=1"), None);
    }

    #[test]
    fn rules_wire_format_matches_agent_parser() {
        let json = serde_json::to_string(&RulesResponse {
            blocked_packages: vec!["com.android.chrome".into()],
            time_limits: HashMap::new(),
            blocked_domains: vec![],
            keywords: vec!["judi online".into()],
            call_rules: CallRules {
                blocked: vec!["+6281".into()],
                allowed: vec!["+6282".into()],
                allowed_only: true,
            },
            capabilities: Capabilities::default(),
            downtime: vec![],
            always_allowed: vec![],
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"blocked_packages":["com.android.chrome"],"time_limits":{},"blocked_domains":[],"keywords":["judi online"],"call_rules":{"blocked":["+6281"],"allowed":["+6282"],"allowed_only":true},"capabilities":{"location":false,"comms":false,"keywords":false},"downtime":[],"always_allowed":[]}"#
        );
    }

    #[test]
    fn rules_wire_format_includes_time_limits() {
        let mut limits = HashMap::new();
        limits.insert("com.instagram.android".to_string(), 30u64);
        let json = serde_json::to_string(&RulesResponse {
            blocked_packages: vec![],
            time_limits: limits,
            blocked_domains: vec![],
            keywords: vec![],
            call_rules: CallRules::default(),
            capabilities: Capabilities::default(),
            downtime: vec![],
            always_allowed: vec![],
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"blocked_packages":[],"time_limits":{"com.instagram.android":30},"blocked_domains":[],"keywords":[],"call_rules":{"blocked":[],"allowed":[],"allowed_only":false},"capabilities":{"location":false,"comms":false,"keywords":false},"downtime":[],"always_allowed":[]}"#
        );
    }

    #[test]
    fn rules_wire_format_includes_blocked_domains() {
        let json = serde_json::to_string(&RulesResponse {
            blocked_packages: vec![],
            time_limits: HashMap::new(),
            blocked_domains: vec!["example.com".into()],
            keywords: vec![],
            call_rules: CallRules::default(),
            capabilities: Capabilities::default(),
            downtime: vec![],
            always_allowed: vec![],
        })
        .unwrap();
        assert_eq!(
            json,
            r#"{"blocked_packages":[],"time_limits":{},"blocked_domains":["example.com"],"keywords":[],"call_rules":{"blocked":[],"allowed":[],"allowed_only":false},"capabilities":{"location":false,"comms":false,"keywords":false},"downtime":[],"always_allowed":[]}"#
        );
    }

    #[test]
    fn status_request_usage_defaults_to_zero() {
        let r: StatusRequest =
            serde_json::from_str(r#"{"token":"t","foreground_package":"com.x","timestamp":5}"#)
                .unwrap();
        assert_eq!(r.usage_today_ms, 0);
        assert!(r.weekly_usage.is_empty());
        assert!(r.location.is_none());
        assert!(r.comms.is_none());
        assert!(r.keyword_alerts.is_empty());
        assert_eq!(r.enforcement_tier, "");
        assert_eq!(r.accessibility_on, None);
        assert!(r.paused_packages.is_empty());
    }

    #[test]
    fn accessibility_going_off_alerts_once_and_names_what_stops() {
        let alert = |before, now, tier| accessibility_alert("Pixel 7", before, now, tier);
        assert_eq!(
            alert(Some(true), Some(false), "accessibility").as_deref(),
            Some("Pixel 7: the agent's Accessibility service is off. App blocking, time limits and website blocking are off until it is turned on.")
        );
        assert_eq!(
            alert(None, Some(false), "device_owner").as_deref(),
            Some("Pixel 7: the agent's Accessibility service is off. Apps with a time limit are paused and website blocking is off until it is turned on.")
        );
        assert_eq!(alert(Some(false), Some(false), "accessibility"), None); // already told
        assert_eq!(alert(Some(false), Some(true), "accessibility"), None);
        assert_eq!(alert(None, None, "accessibility"), None); // an older agent says nothing
    }

    #[test]
    fn the_device_list_learns_accessibility_and_paused_apps_from_the_push() {
        let (s, dir) = fresh_state("paused");
        let pairing = paired_pixel(&dir);
        let sync = Mutex::new(s);
        let push = |on: bool| {
            let body = format!(
                r#"{{"token":"tok","foreground_package":"x","timestamp":5,"enforcement_tier":"device_owner","accessibility_on":{on},"paused_packages":["com.game"]}}"#
            );
            handle_status(&pairing, &sync, &body).1
        };
        assert!(push(true).is_empty());
        assert_eq!(push(false).len(), 1);
        assert!(push(false).is_empty());
        let status = sync.lock().unwrap().statuses["tok"].clone();
        assert_eq!(
            (status.accessibility_on, status.paused_packages),
            (Some(false), vec!["com.game".to_string()])
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_device_list_learns_the_tier_from_the_push() {
        let (s, dir) = fresh_state("tier");
        let pairing = paired_pixel(&dir);
        let sync = Mutex::new(s);
        let body = r#"{"token":"tok","foreground_package":"com.x","timestamp":5,"enforcement_tier":"device_owner"}"#;
        handle_status(&pairing, &sync, body);
        assert_eq!(
            sync.lock().unwrap().statuses["tok"].enforcement_tier,
            "device_owner"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_request_parses_location() {
        let r: StatusRequest = serde_json::from_str(
            r#"{"token":"t","foreground_package":"x","timestamp":5,"location":{"lat":-6.2,"lon":106.8,"accuracy_m":12.5,"time":4}}"#,
        )
        .unwrap();
        assert_eq!(
            r.location,
            Some(Location {
                lat: -6.2,
                lon: 106.8,
                accuracy_m: 12.5,
                time: 4
            })
        );
    }

    #[test]
    fn haversine_known_distances() {
        assert!(haversine_m(-6.0, 106.0, -6.0, 106.0).abs() < 1e-6);
        // One degree of latitude on a 6371 km sphere is ~111.195 km.
        let d = haversine_m(0.0, 0.0, 1.0, 0.0);
        assert!((d - 111_195.0).abs() < 10.0, "got {d}");
    }

    #[test]
    fn every_capability_is_off_until_the_parent_turns_it_on() {
        let (s, dir) = fresh_state("caps-default");
        assert_eq!(s.capabilities, Capabilities::default());
        assert!(rules_json(&s)
            .contains(r#""capabilities":{"location":false,"comms":false,"keywords":false}"#));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_capability_turned_on_is_sent_to_the_phone_and_survives_a_restart() {
        let (mut s, dir) = fresh_state("caps-set");
        s.set_capability("location", true).unwrap();
        s.set_capability("comms", true).unwrap();
        s.set_capability("comms", false).unwrap();
        assert!(rules_json(&s)
            .contains(r#""capabilities":{"location":true,"comms":false,"keywords":false}"#));
        let reloaded = load_or_init(&dir);
        assert_eq!(
            reloaded.capabilities,
            Capabilities {
                location: true,
                comms: false,
                keywords: false
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unknown_capability_is_refused_and_changes_nothing() {
        let (mut s, dir) = fresh_state("caps-unknown");
        assert!(s.set_capability("camera", true).is_err());
        assert_eq!(s.capabilities, Capabilities::default());
        assert!(!dir.join("capabilities.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// A fresh state with every sec2 capability turned on, for tests of the data they gate.
    fn consented_state(name: &str) -> (SyncState, PathBuf) {
        let (mut s, dir) = fresh_state(name);
        for c in ["location", "comms", "keywords"] {
            s.set_capability(c, true).unwrap();
        }
        (s, dir)
    }

    #[test]
    fn a_status_push_keeps_nothing_the_parent_has_not_turned_on() {
        let (s, dir) = fresh_state("caps-drop");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body = r#"{"token":"tok","foreground_package":"com.x","timestamp":5,
            "location":{"lat":-6.2,"lon":106.8},
            "comms":{"sms":[{"address":"+6281","kind":"received","time_ms":5}]},
            "keyword_alerts":[{"keyword":"judi","kind":"typed","app":"com.x","address":"","time_ms":5}]}"#;
        let (_, alerts) = handle_status(&pairing, &sync, body);
        let s = sync.lock().unwrap();
        assert!(alerts.is_empty());
        assert_eq!(s.statuses["tok"].foreground_package, "com.x"); // the push itself is kept
        assert!(s.statuses["tok"].location.is_none());
        assert!(!s.comms.contains_key("tok"));
        assert!(s.keyword_alerts.is_empty());
        drop(s);
        let _ = fs::remove_dir_all(&dir);
    }

    fn fresh_state(name: &str) -> (SyncState, PathBuf) {
        let dir = std::env::temp_dir().join(format!("opg-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (load_or_init(&dir), dir)
    }

    #[test]
    fn a_corrupt_rules_file_stops_the_phone_lifting_every_limit() {
        let (_, dir) = fresh_state("corrupt-rules");
        fs::write(dir.join("rules.json"), "{not json").unwrap();
        let state = Mutex::new(load_or_init(&dir));
        assert!(state.lock().unwrap().rules_corrupt);
        assert_eq!(handle_rules(&state).status_code().0, 503);
    }

    #[test]
    fn a_missing_rules_file_is_not_corruption() {
        let (_, dir) = fresh_state("missing-rules");
        let state = Mutex::new(load_or_init(&dir));
        assert!(!state.lock().unwrap().rules_corrupt);
        assert_eq!(handle_rules(&state).status_code().0, 200);
    }

    #[test]
    fn two_log_rows_at_the_same_millisecond_are_both_kept() {
        let (mut state, _) = fresh_state("same-ms-log");
        let push = || Comms {
            calls: vec![CallEntry {
                number: "0812".into(),
                name: String::new(),
                kind: "incoming".into(),
                time_ms: 7,
                duration_s: 0,
            }],
            sms: vec![
                SmsEntry {
                    address: "0812".into(),
                    kind: "received".into(),
                    time_ms: 7,
                },
                SmsEntry {
                    address: "0812".into(),
                    kind: "sent".into(),
                    time_ms: 7,
                },
            ],
            contacts: vec![],
        };
        state.record_comms("tok", push());
        state.record_comms("tok", push()); // the same rows again must not duplicate
        assert_eq!(state.comms["tok"].calls.len(), 1);
        assert_eq!(state.comms["tok"].sms.len(), 2);
    }

    fn school() -> Zone {
        Zone {
            name: "School".into(),
            lat: -6.1754,
            lon: 106.8272,
            radius_m: 200.0,
        }
    }

    const AT_SCHOOL: Location = Location {
        lat: -6.1754,
        lon: 106.8272,
        accuracy_m: 5.0,
        time: 0,
    };
    const FAR_AWAY: Location = Location {
        lat: -6.9175,
        lon: 107.6191,
        accuracy_m: 5.0,
        time: 0,
    };

    #[test]
    fn geofence_logs_transitions_but_not_first_sighting_or_staying() {
        let (mut s, dir) = fresh_state("geofence");
        s.set_zones(vec![school()]).unwrap();
        let (zones, seeded) = s.record_location("t", &AT_SCHOOL, 1); // seeds only
        assert_eq!(zones, vec!["School"]);
        assert!(seeded.is_empty());
        assert!(s.record_location("t", &AT_SCHOOL, 2).1.is_empty()); // staying inside
        let (zones, left) = s.record_location("t", &FAR_AWAY, 3);
        assert!(zones.is_empty());
        let (_, entered) = s.record_location("t", &AT_SCHOOL, 4);
        // Each call returns exactly the events it caused: those are what get alerted.
        assert_eq!(
            left.iter().chain(&entered).cloned().collect::<Vec<_>>(),
            s.geofence_events
        );
        let got: Vec<(&str, bool, u64)> = s
            .geofence_events
            .iter()
            .map(|e| (e.zone.as_str(), e.entered, e.timestamp))
            .collect();
        assert_eq!(got, vec![("School", false, 3), ("School", true, 4)]);
        // Persisted, so the log survives a dashboard restart.
        assert_eq!(load_or_init(&dir).geofence_events, s.geofence_events);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_a_zone_does_not_log_an_exit() {
        let (mut s, dir) = fresh_state("zone-delete");
        s.set_zones(vec![school()]).unwrap();
        s.record_location("t", &AT_SCHOOL, 1);
        s.set_zones(vec![]).unwrap();
        let (zones, events) = s.record_location("t", &AT_SCHOOL, 2);
        assert!(zones.is_empty() && events.is_empty());
        assert!(s.geofence_events.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Pairing state with one device, "Pixel 7", whose token is "tok".
    fn paired_pixel(dir: &Path) -> SharedPairingState {
        let devices = dir.join("paired-devices.json");
        fs::write(
            &devices,
            r#"[{"token":"tok","device_name":"Pixel 7","paired_at":0}]"#,
        )
        .unwrap();
        SharedPairingState::new(crate::pairing::load_or_init_state(devices))
    }

    #[test]
    fn status_alerts_name_the_device_and_only_for_paired_tokens() {
        let (mut s, dir) = consented_state("alerts");
        s.set_zones(vec![school()]).unwrap();
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let at = |token: &str, lat: f64, lon: f64, ts: u64| {
            format!(
                r#"{{"token":"{token}","foreground_package":"x","timestamp":{ts},"location":{{"lat":{lat},"lon":{lon}}}}}"#
            )
        };
        let alerts = |body: String| handle_status(&pairing, &sync, &body).1;
        assert!(alerts(at("tok", FAR_AWAY.lat, FAR_AWAY.lon, 1)).is_empty()); // first sighting
        assert_eq!(
            alerts(at("tok", AT_SCHOOL.lat, AT_SCHOOL.lon, 2)),
            vec!["Pixel 7 entered School"]
        );
        assert_eq!(
            alerts(at("tok", FAR_AWAY.lat, FAR_AWAY.lon, 3)),
            vec!["Pixel 7 left School"]
        );
        assert!(alerts(at("stranger", AT_SCHOOL.lat, AT_SCHOOL.lon, 4)).is_empty()); // 401, no alert
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_request_parses_weekly_usage() {
        let r: StatusRequest = serde_json::from_str(
            r#"{"token":"t","foreground_package":"com.x","timestamp":5,"weekly_usage":{"com.a":60000}}"#,
        )
        .unwrap();
        assert_eq!(r.weekly_usage["com.a"], 60000);
    }

    fn call(number: &str, name: &str, time_ms: u64) -> CallEntry {
        CallEntry {
            number: number.into(),
            name: name.into(),
            kind: "incoming".into(),
            time_ms,
            duration_s: 0,
        }
    }

    #[test]
    fn comms_log_merges_so_deleted_rows_stay_and_names_refresh() {
        let (mut s, dir) = fresh_state("comms");
        let mom = Contact {
            name: "Mom".into(),
            number: "+6281".into(),
        };
        let first = vec![call("+6281", "", 1), call("+6282", "", 2)];
        s.record_comms(
            "t",
            Comms {
                calls: first,
                sms: vec![],
                contacts: vec![mom.clone()],
            },
        );
        // Row 1 was deleted on the phone, row 2 now has a cached name, row 3 is new.
        let second = vec![call("+6282", "Dad", 2), call("+6283", "", 3)];
        s.record_comms(
            "t",
            Comms {
                calls: second,
                ..Default::default()
            },
        );
        let c = &s.comms["t"];
        assert_eq!(
            c.calls,
            vec![
                call("+6283", "", 3),
                call("+6282", "Dad", 2),
                call("+6281", "", 1)
            ]
        );
        assert_eq!(c.contacts, vec![mom]); // an empty list (not granted) keeps them
                                           // Persisted, and gone once the device is unpaired.
        assert_eq!(load_or_init(&dir).comms, s.comms);
        s.forget_device_logs("t");
        assert!(load_or_init(&dir).comms.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn comms_log_keeps_only_the_newest_rows() {
        let (mut s, dir) = fresh_state("comms-cap");
        let calls = (0..MAX_LOG_ENTRIES as u64 + 5)
            .map(|t| call("+6281", "", t))
            .collect();
        s.record_comms(
            "t",
            Comms {
                calls,
                ..Default::default()
            },
        );
        let kept = &s.comms["t"].calls;
        assert_eq!(kept.len(), MAX_LOG_ENTRIES);
        assert_eq!(kept.last().map(|c| c.time_ms), Some(5)); // 0..=4, the oldest, dropped
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn message_text_is_never_stored_even_if_sent() {
        let (s, dir) = consented_state("comms-text");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body = r#"{"token":"tok","foreground_package":"x","timestamp":1,"comms":{"sms":[
            {"address":"+6281","kind":"received","time_ms":5,"body":"SECRET-TEXT"}]}}"#;
        handle_status(&pairing, &sync, body);
        assert_eq!(sync.lock().unwrap().comms["tok"].sms.len(), 1);
        let saved = fs::read_to_string(dir.join("comms.json")).unwrap();
        assert!(
            saved.contains("+6281") && !saved.contains("SECRET-TEXT"),
            "{saved}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    /// A status push from "tok" carrying `alerts` (a JSON array).
    fn push_alerts(
        pairing: &SharedPairingState,
        sync: &SharedSyncState,
        alerts: &str,
    ) -> Vec<String> {
        let body = format!(
            r#"{{"token":"tok","foreground_package":"x","timestamp":1,"keyword_alerts":{alerts}}}"#
        );
        handle_status(pairing, sync, &body).1
    }

    const TYPED_AND_SMS: &str = r#"[
        {"keyword":"judi","kind":"typed","app":"com.whatsapp","address":"","time_ms":5},
        {"keyword":"narkoba","kind":"sms-received","app":"","address":"+6281","time_ms":6}]"#;

    #[test]
    fn keyword_alerts_notify_once_name_the_device_and_persist() {
        let (s, dir) = consented_state("keywords");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        assert_eq!(
            push_alerts(&pairing, &sync, TYPED_AND_SMS),
            vec![
                "Pixel 7 got an SMS with \"narkoba\" from +6281", // newest first
                "Pixel 7 typed \"judi\" in com.whatsapp",
            ]
        );
        // The same push again (its response got lost): stored once, no second notification.
        assert!(push_alerts(&pairing, &sync, TYPED_AND_SMS).is_empty());
        // A push that repeats one alert within itself: one notification, one row.
        let twice = r#"[{"keyword":"x","kind":"seen","app":"a","time_ms":7},{"keyword":"x","kind":"seen","app":"a","time_ms":7}]"#;
        assert_eq!(push_alerts(&pairing, &sync, twice).len(), 1);
        let stored = sync.lock().unwrap().keyword_alerts.clone();
        assert_eq!(stored.len(), 3);
        assert!(stored.iter().all(|a| a.token == "tok"));
        assert_eq!(load_or_init(&dir).keyword_alerts, stored);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keyword_alert_keeps_no_text_and_no_payload_token() {
        let (s, dir) = consented_state("keywords-text");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        push_alerts(
            &pairing,
            &sync,
            r#"[{"token":"someone-else","keyword":"judi","kind":"seen","app":"com.x","time_ms":5,"text":"SECRET-TEXT"}]"#,
        );
        let saved = fs::read_to_string(dir.join("keyword-alerts.json")).unwrap();
        assert!(
            saved.contains("judi") && !saved.contains("SECRET-TEXT"),
            "{saved}"
        );
        assert_eq!(sync.lock().unwrap().keyword_alerts[0].token, "tok");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_backlog_of_keyword_alerts_collapses_into_one_summary_line() {
        let (s, dir) = consented_state("keywords-burst");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let many: Vec<String> = (0..10)
            .map(|t| format!(r#"{{"keyword":"judi","kind":"seen","app":"com.x","time_ms":{t}}}"#))
            .collect();
        let lines = push_alerts(&pairing, &sync, &format!("[{}]", many.join(",")));
        assert_eq!(lines.len(), MAX_NOTIFIED_ALERTS + 1);
        assert_eq!(lines.last().unwrap(), "Pixel 7: 7 more keyword alerts");
        assert_eq!(sync.lock().unwrap().keyword_alerts.len(), 10); // all kept, only notifications capped
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpairing_forgets_only_that_devices_keyword_alerts() {
        let (mut s, dir) = fresh_state("keywords-unpair");
        let alert = |time_ms| KeywordAlert {
            token: String::new(),
            keyword: "judi".into(),
            kind: "seen".into(),
            app: "com.x".into(),
            address: String::new(),
            time_ms,
        };
        s.record_keyword_alerts("a", vec![alert(1)]);
        s.record_keyword_alerts("b", vec![alert(2)]);
        s.forget_device_logs("a");
        let left: Vec<String> = load_or_init(&dir)
            .keyword_alerts
            .into_iter()
            .map(|a| a.token)
            .collect();
        assert_eq!(left, vec!["b"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpairing_forgets_that_devices_zone_visits_usage_and_presence() {
        let (mut s, dir) = fresh_state("unpair-history");
        s.set_zones(vec![school()]).unwrap();
        for t in ["a", "b"] {
            s.record_location(t, &FAR_AWAY, 1);
            s.record_location(t, &AT_SCHOOL, 2); // entered School
            s.set_weekly_usage(t.into(), WeeklyUsage::from([("com.x".to_string(), 60_000)]));
        }
        s.forget_device_logs("a");
        let saved = load_or_init(&dir);
        let event_tokens: Vec<&str> = saved
            .geofence_events
            .iter()
            .map(|e| e.token.as_str())
            .collect();
        assert_eq!(event_tokens, vec!["b"]);
        assert_eq!(saved.weekly_usage.keys().collect::<Vec<_>>(), vec!["b"]);
        // Paired again later, its first fix only seeds presence: no stale "left School".
        assert!(s.record_location("a", &FAR_AWAY, 3).1.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_push_that_waited_out_an_unpair_records_nothing() {
        let (s, dir) = consented_state("unpair-race");
        let sync = SharedSyncState::new(s);
        let pairing = paired_pixel(&dir);
        let body = r#"{"token":"tok","foreground_package":"x","timestamp":5,"weekly_usage":{"com.x":60000},
            "comms":{"calls":[{"number":"+62811","kind":"incoming","time_ms":1}]}}"#;
        let (status, saved) = std::thread::scope(|s| {
            let held = sync.lock().unwrap(); // the push queues behind another phone's save
            let push = s.spawn(|| handle_status(&pairing, &sync, body).0.status_code().0);
            std::thread::sleep(std::time::Duration::from_millis(200));
            // The parent unpairs meanwhile: same steps as the unpair_device command.
            pairing.lock().unwrap().unpair("tok").unwrap();
            drop(held);
            sync.lock().unwrap().forget_device_logs("tok");
            (push.join().unwrap(), load_or_init(&dir))
        });
        assert_eq!(status, 401);
        assert!(saved.weekly_usage.is_empty() && saved.comms.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_daily_limit_longer_than_a_day_is_refused() {
        let (mut s, dir) = fresh_state("limit-bounds");
        s.set_time_limits(HashMap::from([("com.x".to_string(), 1440)]))
            .unwrap();
        assert!(s
            .set_time_limits(HashMap::from([("com.x".to_string(), 1441)]))
            .is_err());
        assert_eq!(load_or_init(&dir).time_limits["com.x"], 1440); // the refused one never saved
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_change_that_cannot_be_saved_never_reaches_the_phone() {
        let (mut s, dir) = fresh_state("unsaved-changes");
        for f in ["time-limits.json", "rules.json", "capabilities.json"] {
            fs::create_dir(dir.join(f)).unwrap(); // a folder where the file goes
        }
        assert!(s
            .set_time_limits(HashMap::from([("com.x".to_string(), 30)]))
            .is_err());
        assert!(s.set_blocked_packages(vec!["com.y".into()]).is_err());
        assert!(s.set_capability("comms", true).is_err());
        let rules = rules_json(&s);
        assert!(
            !rules.contains("com.x") && !rules.contains("com.y"),
            "{rules}"
        );
        assert!(!s.capabilities.comms);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keywords_persist_and_reach_the_phone() {
        let (mut s, dir) = fresh_state("keywords-list");
        s.set_keywords(vec!["judi online".into()]).unwrap();
        assert!(rules_json(&s).contains(r#""keywords":["judi online"]"#));
        assert_eq!(load_or_init(&dir).keywords, vec!["judi online"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_rules_persist_and_reach_the_phone() {
        let (mut s, dir) = fresh_state("call-rules");
        let rules = CallRules {
            blocked: vec!["+62 812-3456".into()],
            allowed: vec![],
            allowed_only: true,
        };
        s.set_call_rules(rules.clone()).unwrap();
        assert!(rules_json(&s).contains(
            r#""call_rules":{"blocked":["+62 812-3456"],"allowed":[],"allowed_only":true}"#
        ));
        assert_eq!(load_or_init(&dir).call_rules, rules);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_rules_saved_before_this_version_load_as_none() {
        assert_eq!(
            serde_json::from_str::<CallRules>("{}").unwrap(),
            CallRules::default()
        );
    }

    #[test]
    fn downtime_and_always_allowed_persist_and_reach_the_phone() {
        let (mut s, dir) = fresh_state("downtime-list");
        let schedule = DowntimeSchedule {
            active: true,
            days: vec![
                opg_core::policy::model::Weekday::Mon,
                opg_core::policy::model::Weekday::Sun,
            ],
            start_minute: 1320,
            end_minute: 360,
        };
        s.set_downtime(vec![schedule.clone()]).unwrap();
        s.set_always_allowed(vec!["com.school".into()]).unwrap();
        assert!(rules_json(&s).contains(
            r#""downtime":[{"active":true,"days":["mon","sun"],"start_minute":1320,"end_minute":360}],"always_allowed":["com.school"]"#
        ));
        let saved = load_or_init(&dir);
        assert_eq!(saved.downtime, vec![schedule]);
        assert_eq!(saved.always_allowed, vec!["com.school"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn downtime_setter_refuses_an_invalid_window_and_keeps_the_old_one() {
        let (mut s, dir) = fresh_state("downtime-invalid");
        let good = DowntimeSchedule {
            active: true,
            days: vec![opg_core::policy::model::Weekday::Mon],
            start_minute: 600,
            end_minute: 700,
        };
        s.set_downtime(vec![good.clone()]).unwrap();
        let bad = DowntimeSchedule {
            start_minute: 1440,
            ..good.clone()
        };
        assert!(s.set_downtime(vec![bad]).is_err());
        assert_eq!(s.downtime, vec![good]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_payload_without_enforcement_failures_still_parses() {
        let req: StatusRequest =
            serde_json::from_str(r#"{"token":"t","foreground_package":"com.x","timestamp":1}"#)
                .unwrap();
        assert!(req.enforcement_failures.is_empty());
    }

    #[test]
    fn enforcement_failures_are_deduplicated_and_capped() {
        let mut list = vec![
            EnforcementFailure {
                code: "home_failed".into(),
                package: "com.a".into(),
            },
            EnforcementFailure {
                code: "home_failed".into(),
                package: "com.a".into(),
            },
            EnforcementFailure {
                code: "home_failed".into(),
                package: "com.b".into(),
            },
        ];
        for i in 0..60 {
            list.push(EnforcementFailure {
                code: "suspend_error".into(),
                package: format!("p{i}"),
            });
        }
        let cleaned = clean_failures(list);
        assert_eq!(cleaned.len(), 50);
        assert_eq!(cleaned[0].package, "com.a");
        assert_eq!(cleaned[1].package, "com.b");
    }
}
