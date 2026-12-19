mod cert;
mod e2e;
mod lock;
mod pairing;
mod persist;
mod sync;

use lock::{DashboardLock, LockStatus};
use opg_core::policy::model::DowntimeSchedule;
use opg_core::webfilter::catalog::{AppCatalogEntry, AppSelection};
use opg_core::webfilter::filterlist::FilterSubscription;
use pairing::{PairedDevice, SharedPairingState};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sync::{
    CallRules, Capabilities, Comms, DataUsageEntry, DeviceStatus, DomainEntry, ExceptionRequest,
    FilterPreview, GeofenceEvent, KeywordAlert, LocationEntry, NotificationEntry, SharedSyncState,
    SosAlert, WeeklyUsage, Zone,
};
use tauri::Manager;
use tauri_plugin_notification::NotificationExt;

#[derive(Serialize)]
struct PairingInfo {
    code: String,
    lan_ip: String,
    port: u16,
    remote_host: String,
    remote_has_key: bool,
}

#[tauri::command]
fn get_pairing_info(state: tauri::State<Arc<SharedPairingState>>) -> PairingInfo {
    let guard = state.lock().unwrap();
    let remote = guard.remote_config();
    PairingInfo {
        code: guard.code.clone(),
        lan_ip: pairing::local_lan_ip(),
        port: pairing::PAIRING_PORT,
        remote_host: remote.host,
        remote_has_key: !remote.auth_key.is_empty(),
    }
}

/// Saves the optional tailnet path the next pairing hands to the phone. An
/// empty host clears it; an empty key keeps the stored one (it is write-only
/// from the UI).
#[tauri::command]
fn set_remote_config(
    host: String,
    auth_key: String,
    state: tauri::State<Arc<SharedPairingState>>,
) -> Result<(), String> {
    let guard = state.lock().unwrap();
    let host = host.trim();
    if host.is_empty() {
        return guard.clear_remote_config();
    }
    let mut config = guard.remote_config();
    config.host = host.to_string();
    let key = auth_key.trim();
    if !key.is_empty() {
        config.auth_key = key.to_string();
    }
    guard.save_remote_config(&config)
}

#[tauri::command]
fn list_paired_devices(state: tauri::State<Arc<SharedPairingState>>) -> Vec<PairedDevice> {
    state.lock().unwrap().devices.clone()
}

#[tauri::command]
fn get_blocked_apps(state: tauri::State<Arc<SharedSyncState>>) -> Vec<String> {
    state.lock().unwrap().blocked_packages.clone()
}

#[tauri::command]
fn set_blocked_apps(
    packages: Vec<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    guard.set_blocked_packages(packages.clone())?;
    guard.record_audit(
        "apps.block",
        &format!("blocked apps: {}", packages.join(", ")),
    );
    Ok(())
}

#[tauri::command]
fn get_blocked_domains(state: tauri::State<Arc<SharedSyncState>>) -> Vec<String> {
    state.lock().unwrap().blocked_domains.clone()
}

#[tauri::command]
fn list_apps(state: tauri::State<Arc<SharedSyncState>>) -> Result<Vec<AppCatalogEntry>, String> {
    state
        .lock()
        .unwrap()
        .catalog()
        .map(|catalog| catalog.entries().to_vec())
}

#[tauri::command]
fn list_custom_apps(state: tauri::State<Arc<SharedSyncState>>) -> Vec<AppCatalogEntry> {
    state.lock().unwrap().custom_apps.clone()
}

#[tauri::command]
fn save_custom_app(
    entry: AppCatalogEntry,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().save_custom_app(entry)
}

#[tauri::command]
fn delete_custom_app(id: String, state: tauri::State<Arc<SharedSyncState>>) -> Result<(), String> {
    state.lock().unwrap().delete_custom_app(id)
}

#[tauri::command]
fn get_app_selection(state: tauri::State<Arc<SharedSyncState>>) -> AppSelection {
    state.lock().unwrap().app_selection.clone()
}

#[tauri::command]
fn set_app_selection(
    selection: AppSelection,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().set_app_selection(selection)
}

#[tauri::command]
fn export_app_catalog(state: tauri::State<Arc<SharedSyncState>>) -> Result<String, String> {
    state.lock().unwrap().export_app_catalog()
}

#[tauri::command]
fn import_app_catalog(
    json: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<usize, String> {
    state.lock().unwrap().import_app_catalog(&json)
}

#[tauri::command]
fn set_blocked_domains(
    domains: Vec<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    guard.set_blocked_domains(domains.clone())?;
    guard.record_audit(
        "domains.block",
        &format!("blocked domains: {}", domains.len()),
    );
    Ok(())
}

#[tauri::command]
fn preview_filter_import(
    path: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<FilterPreview, String> {
    state.lock().unwrap().preview_filter_import(&path)
}

#[tauri::command]
fn apply_filter_import(
    path: String,
    name: String,
    category: Option<String>,
    replace: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<FilterSubscription, String> {
    state.lock().unwrap().apply_filter_import(
        &path,
        &name,
        category.as_deref().unwrap_or(""),
        replace,
    )
}

#[tauri::command]
fn rules_payload_size(state: tauri::State<Arc<SharedSyncState>>) -> Result<usize, String> {
    state.lock().unwrap().rules_payload_size()
}

#[tauri::command]
fn list_filter_subscriptions(state: tauri::State<Arc<SharedSyncState>>) -> Vec<FilterSubscription> {
    state.lock().unwrap().filter_subscriptions.clone()
}

#[tauri::command]
fn set_filter_subscription_enabled(
    id: String,
    enabled: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state
        .lock()
        .unwrap()
        .set_filter_subscription_enabled(&id, enabled)
}

#[tauri::command]
fn delete_filter_subscription(
    id: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().delete_filter_subscription(&id)
}

#[tauri::command]
fn get_keywords(state: tauri::State<Arc<SharedSyncState>>) -> Vec<String> {
    state.lock().unwrap().keywords.clone()
}

#[tauri::command]
fn set_keywords(
    keywords: Vec<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    guard.set_keywords(keywords.clone())?;
    guard.record_audit("keywords.set", &format!("keywords: {}", keywords.len()));
    Ok(())
}

#[tauri::command]
fn get_capabilities(state: tauri::State<Arc<SharedSyncState>>) -> Capabilities {
    state.lock().unwrap().capabilities.clone()
}

/// sec2: the dashboard asks the parent to confirm the disclosure before calling this with `true`.
#[tauri::command]
fn set_capability(
    name: String,
    enabled: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<Capabilities, String> {
    let mut sync = state.lock().unwrap();
    sync.set_capability(&name, enabled)?;
    sync.record_audit("capability.set", &format!("{name}={enabled}"));
    Ok(sync.capabilities.clone())
}

#[tauri::command]
fn get_call_rules(state: tauri::State<Arc<SharedSyncState>>) -> CallRules {
    state.lock().unwrap().call_rules.clone()
}

#[tauri::command]
fn set_call_rules(
    rules: CallRules,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().set_call_rules(rules)
}

#[tauri::command]
fn get_downtime(state: tauri::State<Arc<SharedSyncState>>) -> Vec<DowntimeSchedule> {
    state.lock().unwrap().downtime.clone()
}

#[tauri::command]
fn set_downtime(
    downtime: Vec<DowntimeSchedule>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().set_downtime(downtime)
}

#[tauri::command]
fn get_always_allowed(state: tauri::State<Arc<SharedSyncState>>) -> Vec<String> {
    state.lock().unwrap().always_allowed.clone()
}

#[tauri::command]
fn set_always_allowed(
    packages: Vec<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().set_always_allowed(packages)
}

#[tauri::command]
fn get_keyword_alerts(state: tauri::State<Arc<SharedSyncState>>) -> Vec<KeywordAlert> {
    state.lock().unwrap().keyword_alerts.clone()
}

#[tauri::command]
fn get_time_limits(state: tauri::State<Arc<SharedSyncState>>) -> HashMap<String, u64> {
    state.lock().unwrap().time_limits.clone()
}

#[tauri::command]
fn get_app_exceptions(
    state: tauri::State<Arc<SharedSyncState>>,
) -> Vec<opg_core::policy::exception::TemporaryException> {
    state.lock().unwrap().app_exceptions.clone()
}

#[tauri::command]
fn grant_app_exception(
    package: String,
    minutes: u64,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().grant_app_exception(package, minutes)
}

#[tauri::command]
fn clear_app_exceptions(state: tauri::State<Arc<SharedSyncState>>) -> Result<(), String> {
    state.lock().unwrap().clear_app_exceptions()
}

#[tauri::command]
fn get_exception_requests(state: tauri::State<Arc<SharedSyncState>>) -> Vec<ExceptionRequest> {
    state.lock().unwrap().exception_requests.clone()
}

/// Approves or rejects a child's request. Approving needs the unlocked
/// dashboard (the command gate) and is capped at one hour by opg-core.
#[tauri::command]
fn decide_exception_request(
    id: String,
    approve: bool,
    minutes: u64,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    let request = guard
        .exception_requests
        .iter()
        .find(|r| r.id == id)
        .cloned()
        .ok_or("The request no longer exists.")?;
    if approve {
        guard.grant_app_exception(request.package.clone(), minutes)?;
        guard.record_audit(
            "exception.approve",
            &format!("{} for {} min", request.package, minutes),
        );
    } else {
        guard.record_audit("exception.reject", &request.package);
    }
    guard.resolve_exception_request(&id);
    Ok(())
}

#[tauri::command]
fn get_blocked_categories(
    token: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> std::collections::HashMap<String, u32> {
    state
        .lock()
        .unwrap()
        .blocked_categories
        .get(&token)
        .cloned()
        .unwrap_or_default()
}

#[tauri::command]
fn get_data_usage(token: String, state: tauri::State<Arc<SharedSyncState>>) -> Vec<DataUsageEntry> {
    state
        .lock()
        .unwrap()
        .data_usage
        .get(&token)
        .cloned()
        .unwrap_or_default()
}

#[tauri::command]
fn list_location_history(
    token: Option<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Vec<LocationEntry> {
    state.lock().unwrap().location_history(token.as_deref())
}

#[tauri::command]
fn clear_location_history(
    token: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<u64, String> {
    let mut guard = state.lock().unwrap();
    let removed = guard.clear_location_history(&token)?;
    guard.record_audit("location.history_clear", &format!("{removed} samples"));
    Ok(removed)
}

#[tauri::command]
fn get_silent_mode(state: tauri::State<Arc<SharedSyncState>>) -> bool {
    state.lock().unwrap().silent_mode()
}

#[tauri::command]
fn set_silent_mode(
    enabled: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<bool, String> {
    let mut guard = state.lock().unwrap();
    guard.set_silent_mode(enabled)?;
    guard.record_audit("silent_mode.set", if enabled { "on" } else { "off" });
    Ok(guard.silent_mode())
}

#[tauri::command]
fn get_chat_evidence(state: tauri::State<Arc<SharedSyncState>>) -> bool {
    state.lock().unwrap().chat_evidence()
}

#[tauri::command]
fn set_chat_evidence(
    enabled: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<bool, String> {
    let mut guard = state.lock().unwrap();
    guard.set_chat_evidence(enabled)?;
    guard.record_audit("chat_evidence.set", if enabled { "on" } else { "off" });
    Ok(guard.chat_evidence())
}

#[tauri::command]
fn wipe_chat_evidence(state: tauri::State<Arc<SharedSyncState>>) -> Result<u64, String> {
    let mut guard = state.lock().unwrap();
    let cutoff = guard.wipe_chat_evidence()?;
    guard.record_audit("chat_evidence.wipe", &cutoff.to_string());
    Ok(cutoff)
}

#[tauri::command]
fn get_message_content_consent(state: tauri::State<Arc<SharedSyncState>>) -> bool {
    state.lock().unwrap().message_content_consent()
}

#[tauri::command]
fn set_message_content_consent(
    enabled: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<bool, String> {
    let mut guard = state.lock().unwrap();
    guard.set_message_content_consent(enabled)?;
    guard.record_audit("message_content.set", if enabled { "on" } else { "off" });
    Ok(guard.message_content_consent())
}

#[tauri::command]
fn request_message_content(
    device: String,
    kind: String,
    record_id: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<opg_core::events::content::ContentRequest, String> {
    let kind = match kind.as_str() {
        "sms" => opg_core::events::content::ContentKind::Sms,
        "notification" => opg_core::events::content::ContentKind::Notification,
        _ => return Err("Unknown content kind.".into()),
    };
    let mut guard = state.lock().unwrap();
    let request = guard.request_content(&device, kind, &record_id)?;
    guard.record_audit("content.request", &request.id);
    Ok(request)
}

/// Returns the revealed body once, then drops it from memory.
#[tauri::command]
fn take_content_result(
    id: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Option<opg_core::events::content::ContentResult> {
    state.lock().unwrap().take_content_result(&id)
}

#[tauri::command]
fn get_remote_session_consent(state: tauri::State<Arc<SharedSyncState>>) -> bool {
    state.lock().unwrap().remote_session_consent()
}

#[tauri::command]
fn set_remote_session_consent(
    enabled: bool,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<bool, String> {
    let mut guard = state.lock().unwrap();
    guard.set_remote_session_consent(enabled)?;
    guard.record_audit("remote_session.set", if enabled { "on" } else { "off" });
    Ok(guard.remote_session_consent())
}

#[tauri::command]
fn start_remote_session(
    device: String,
    kind: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<opg_core::events::remote::RemoteRequest, String> {
    let mut guard = state.lock().unwrap();
    let request = guard.start_remote_session(&device, &kind)?;
    guard.record_audit("remote.start", &format!("{device} {kind}"));
    Ok(request)
}

#[tauri::command]
fn stop_remote_session(state: tauri::State<Arc<SharedSyncState>>) -> Result<(), String> {
    let mut guard = state.lock().unwrap();
    guard.stop_remote_session()?;
    guard.record_audit("remote.stop", "by parent");
    Ok(())
}

#[tauri::command]
fn take_remote_frame(
    id: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Option<opg_core::events::remote::RemoteFrame> {
    state.lock().unwrap().take_remote_frame(&id)
}

#[tauri::command]
fn get_audit_log(
    limit: u32,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Vec<opg_core::events::audit::AuditEntry> {
    state.lock().unwrap().audit_log.recent(limit as usize)
}

#[tauri::command]
fn get_retention_days(
    kind: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<u32, String> {
    let kind = opg_core::RecordKind::parse(&kind).ok_or("Unknown record kind.")?;
    state.lock().unwrap().retention_days(kind)
}

#[tauri::command]
fn set_retention_days(
    kind: String,
    days: u32,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    let kind = opg_core::RecordKind::parse(&kind).ok_or("Unknown record kind.")?;
    let mut guard = state.lock().unwrap();
    guard.set_retention_days(kind, days)?;
    guard.record_audit("retention.set", &format!("{}={} days", kind.as_str(), days));
    Ok(())
}

/// Deletes every stored record. The page must export first; there is no undo.
#[tauri::command]
fn delete_all_records(state: tauri::State<Arc<SharedSyncState>>) -> Result<u64, String> {
    let mut guard = state.lock().unwrap();
    let removed = guard.delete_all_records()?;
    guard.record_audit("records.delete_all", &format!("deleted {removed} records"));
    Ok(removed)
}

#[tauri::command]
fn prune_records(state: tauri::State<Arc<SharedSyncState>>) -> Result<u64, String> {
    state.lock().unwrap().prune_records()
}

#[tauri::command]
fn set_time_limits(
    limits: HashMap<String, u64>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().set_time_limits(limits)
}

#[tauri::command]
fn list_records(
    kind: opg_core::RecordKind,
    from_ms: u64,
    to_ms: u64,
    limit: u32,
    offset: u32,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<Vec<opg_core::Record>, String> {
    state
        .lock()
        .unwrap()
        .records(kind, from_ms, to_ms, limit, offset)
}

#[tauri::command]
fn write_records(
    records: Vec<opg_core::RecordInput>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().write_records(records)
}

#[tauri::command]
fn export_state(
    path: String,
    passphrase: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().export_state(path, passphrase)
}

#[tauri::command]
fn import_state(
    path: String,
    passphrase: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<opg_core::ImportReport, String> {
    state.lock().unwrap().import_state(path, passphrase)
}

#[tauri::command]
fn get_weekly_report(token: String, state: tauri::State<Arc<SharedSyncState>>) -> WeeklyUsage {
    state
        .lock()
        .unwrap()
        .weekly_usage
        .get(&token)
        .cloned()
        .unwrap_or_default()
}

#[tauri::command]
fn get_comms(token: String, state: tauri::State<Arc<SharedSyncState>>) -> Comms {
    state
        .lock()
        .unwrap()
        .comms
        .get(&token)
        .cloned()
        .unwrap_or_default()
}

#[tauri::command]
fn get_zones(state: tauri::State<Arc<SharedSyncState>>) -> Vec<Zone> {
    state.lock().unwrap().zones.clone()
}

#[tauri::command]
fn set_zones(zones: Vec<Zone>, state: tauri::State<Arc<SharedSyncState>>) -> Result<(), String> {
    state.lock().unwrap().set_zones(zones)
}

#[tauri::command]
fn get_geofence_events(state: tauri::State<Arc<SharedSyncState>>) -> Vec<GeofenceEvent> {
    state.lock().unwrap().geofence_events.clone()
}

#[tauri::command]
fn get_emergency_contact(state: tauri::State<Arc<SharedSyncState>>) -> String {
    state.lock().unwrap().emergency_contact.clone()
}

#[tauri::command]
fn set_emergency_contact(
    number: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<(), String> {
    state.lock().unwrap().set_emergency_contact(number)
}

#[tauri::command]
fn get_sos_alerts(state: tauri::State<Arc<SharedSyncState>>) -> Vec<SosAlert> {
    state.lock().unwrap().sos_alerts.clone()
}

#[tauri::command]
fn dismiss_sos(id: String, state: tauri::State<Arc<SharedSyncState>>) -> Result<(), String> {
    state.lock().unwrap().dismiss_sos(&id);
    Ok(())
}

#[tauri::command]
fn list_domain_history(
    token: Option<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Vec<DomainEntry> {
    state.lock().unwrap().domain_history(token.as_deref())
}

#[tauri::command]
fn get_notifications(
    token: Option<String>,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Vec<NotificationEntry> {
    state.lock().unwrap().notification_summary(token.as_deref())
}

#[tauri::command]
fn delete_domain_entry(
    id: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<bool, String> {
    state.lock().unwrap().delete_domain_entry(&id)
}

#[tauri::command]
fn clear_domain_history(
    token: String,
    state: tauri::State<Arc<SharedSyncState>>,
) -> Result<u64, String> {
    state.lock().unwrap().clear_domain_history(&token)
}

#[tauri::command]
fn list_device_status(state: tauri::State<Arc<SharedSyncState>>) -> Vec<DeviceStatus> {
    state.lock().unwrap().statuses.values().cloned().collect()
}

#[tauri::command]
fn unpair_device(
    token: String,
    pairing: tauri::State<Arc<SharedPairingState>>,
    sync: tauri::State<Arc<SharedSyncState>>,
) -> Result<bool, String> {
    let removed = pairing.lock().unwrap().unpair(&token)?;
    let mut guard = sync.lock().unwrap();
    guard.statuses.remove(&token);
    // Third parties' numbers and what the child read: gone once the parent unpairs the phone.
    guard.forget_device_logs(&token);
    Ok(removed)
}

type SharedLock = Mutex<DashboardLock>;

#[tauri::command]
fn lock_status(lock: tauri::State<SharedLock>) -> LockStatus {
    lock.lock().unwrap().status(pairing::now_secs())
}

#[tauri::command]
fn create_passphrase(passphrase: String, lock: tauri::State<SharedLock>) -> Result<(), String> {
    lock.lock().unwrap().create(&passphrase)
}

#[tauri::command]
fn unlock_dashboard(passphrase: String, lock: tauri::State<SharedLock>) -> Result<(), String> {
    lock.lock()
        .unwrap()
        .unlock(&passphrase, pairing::now_secs())
}

#[tauri::command]
fn lock_dashboard(lock: tauri::State<SharedLock>) {
    lock.lock().unwrap().lock();
}

#[tauri::command]
fn recovery_status(lock: tauri::State<SharedLock>) -> bool {
    lock.lock().unwrap().recovery_available()
}

#[tauri::command]
fn create_recovery_code(lock: tauri::State<SharedLock>) -> Result<String, String> {
    lock.lock().unwrap().create_recovery()
}

#[tauri::command]
fn recover_dashboard(
    code: String,
    new_passphrase: String,
    lock: tauri::State<SharedLock>,
) -> Result<(), String> {
    lock.lock()
        .unwrap()
        .recover(&code, &new_passphrase, pairing::now_secs())
}

#[tauri::command]
fn change_passphrase(
    current: String,
    replacement: String,
    lock: tauri::State<SharedLock>,
) -> Result<(), String> {
    lock.lock()
        .unwrap()
        .change(&current, &replacement, pairing::now_secs())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    with_commands(tauri::Builder::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir());
            let _ = std::fs::create_dir_all(&data_dir);

            let pairing_state = Arc::new(SharedPairingState::new(pairing::load_or_init_state(
                data_dir.join("paired-devices.json"),
            )));
            let sync_state = Arc::new(SharedSyncState::new(sync::load_or_init(&data_dir)));

            app.manage(Mutex::new(DashboardLock::load(
                data_dir.join("dashboard-lock.json"),
            )));
            app.manage(pairing_state.clone());
            app.manage(sync_state.clone());

            let handle = app.handle().clone();
            let server_cert = cert::load_or_generate(
                &data_dir.join("sync-cert.pem"),
                &data_dir.join("sync-key.pem"),
            );
            std::thread::spawn(move || {
                pairing::run_server(pairing_state, sync_state, server_cert, move |alert| {
                    // A refused notification (e.g. alerts turned off) must not stop the sync server.
                    let _ = handle
                        .notification()
                        .builder()
                        .title("Pagari Saja")
                        .body(alert)
                        .show();
                })
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// The one place the app gets its commands, shared with the tests so they check what runs.
fn with_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(gated)
}

/// sec3: every command passes here, so a new one is guarded without anyone remembering to.
fn gated<R: tauri::Runtime>(invoke: tauri::ipc::Invoke<R>) -> bool {
    let unlocked = invoke
        .message
        .webview()
        .try_state::<SharedLock>()
        .is_some_and(|lock| lock.lock().unwrap().is_unlocked());
    if !lock::command_allowed(invoke.message.command(), unlocked) {
        invoke.resolver.reject("The dashboard is locked.");
        return true;
    }
    commands(invoke)
}

fn commands<R: tauri::Runtime>(invoke: tauri::ipc::Invoke<R>) -> bool {
    let handler: fn(tauri::ipc::Invoke<R>) -> bool = tauri::generate_handler![
        lock_status,
        create_passphrase,
        unlock_dashboard,
        lock_dashboard,
        change_passphrase,
        recovery_status,
        create_recovery_code,
        recover_dashboard,
        get_pairing_info,
        set_remote_config,
        list_paired_devices,
        get_blocked_apps,
        set_blocked_apps,
        get_blocked_domains,
        set_blocked_domains,
        list_apps,
        list_custom_apps,
        save_custom_app,
        delete_custom_app,
        get_app_selection,
        set_app_selection,
        export_app_catalog,
        import_app_catalog,
        preview_filter_import,
        apply_filter_import,
        rules_payload_size,
        list_filter_subscriptions,
        set_filter_subscription_enabled,
        delete_filter_subscription,
        get_keywords,
        set_keywords,
        get_keyword_alerts,
        get_capabilities,
        set_capability,
        get_call_rules,
        set_call_rules,
        get_downtime,
        set_downtime,
        get_always_allowed,
        set_always_allowed,
        get_time_limits,
        set_time_limits,
        get_app_exceptions,
        grant_app_exception,
        clear_app_exceptions,
        get_exception_requests,
        decide_exception_request,
        get_retention_days,
        set_retention_days,
        get_audit_log,
        get_silent_mode,
        set_silent_mode,
        get_chat_evidence,
        set_chat_evidence,
        wipe_chat_evidence,
        get_message_content_consent,
        set_message_content_consent,
        request_message_content,
        take_content_result,
        get_remote_session_consent,
        set_remote_session_consent,
        start_remote_session,
        stop_remote_session,
        take_remote_frame,
        list_location_history,
        get_data_usage,
        get_blocked_categories,
        clear_location_history,
        delete_all_records,
        prune_records,
        list_records,
        write_records,
        export_state,
        import_state,
        get_weekly_report,
        get_comms,
        get_zones,
        set_zones,
        get_geofence_events,
        get_emergency_contact,
        set_emergency_contact,
        get_sos_alerts,
        dismiss_sos,
        list_domain_history,
        get_notifications,
        delete_domain_entry,
        clear_domain_history,
        list_device_status,
        unpair_device,
        e2e::e2e_pairing_code,
        e2e::e2e_pair_selftest,
        e2e::e2e_session_selftest,
        e2e::e2e_tcp_selftest,
        e2e::e2e_mdns_browse_once
    ];
    handler(invoke)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use tauri::test::{
        INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
    };

    fn call(
        webview: &tauri::WebviewWindow<MockRuntime>,
        cmd: &str,
        body: Value,
    ) -> Result<Value, Value> {
        get_ipc_response(
            webview,
            tauri::webview::InvokeRequest {
                cmd: cmd.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|reply| reply.deserialize::<Value>().unwrap())
    }

    #[test]
    fn a_locked_dashboard_answers_only_the_lock_screen() {
        let dir = std::env::temp_dir().join(format!("opg-gate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let app = with_commands(mock_builder())
            .build(mock_context(noop_assets()))
            .unwrap();
        app.manage(Mutex::new(DashboardLock::load(
            dir.join("dashboard-lock.json"),
        )));
        app.manage(Arc::new(SharedPairingState::new(
            pairing::load_or_init_state(dir.join("paired-devices.json")),
        )));
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let locked = Err(json!("The dashboard is locked."));

        assert_eq!(call(&webview, "list_paired_devices", json!({})), locked);
        assert_eq!(call(&webview, "get_pairing_info", json!({})), locked);
        assert!(call(&webview, "lock_status", json!({})).is_ok());
        assert!(
            call(
                &webview,
                "create_passphrase",
                json!({ "passphrase": "correct horse" })
            )
            .is_ok()
        );
        assert_eq!(
            call(&webview, "list_paired_devices", json!({})),
            Ok(json!([]))
        );

        assert!(call(&webview, "lock_dashboard", json!({})).is_ok());
        assert_eq!(call(&webview, "list_paired_devices", json!({})), locked);
        assert!(
            call(
                &webview,
                "unlock_dashboard",
                json!({ "passphrase": "wrong one" })
            )
            .is_err()
        );
        assert_eq!(call(&webview, "list_paired_devices", json!({})), locked);
        assert!(
            call(
                &webview,
                "unlock_dashboard",
                json!({ "passphrase": "correct horse" })
            )
            .is_ok()
        );
        assert_eq!(
            call(&webview, "list_paired_devices", json!({})),
            Ok(json!([]))
        );
    }
}
