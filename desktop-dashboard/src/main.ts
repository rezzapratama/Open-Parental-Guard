import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { formatBytes, formatDuration, topCategories } from "./report.ts";

interface PairingInfo {
  code: string;
  lan_ip: string;
  port: number;
  remote_host: string;
  remote_has_key: boolean;
}

interface PairedDevice {
  token: string;
  device_name: string;
  paired_at: number;
  /** Empty for a phone paired by a dashboard older than release codes: it can't be told to let go. */
  release_code: string;
}

interface DeviceLocation {
  lat: number;
  lon: number;
  accuracy_m: number;
  time: number;
  /** false when the phone reported a mock provider; absent from older agents. */
  trusted?: boolean;
}

interface DeviceStatus {
  token: string;
  foreground_package: string;
  timestamp: number;
  usage_today_ms: number;
  location?: DeviceLocation | null;
  /** Why location is not flowing: ok, no_permission or disabled. Absent from older agents. */
  location_status?: string | null;
  zones?: string[];
  enforcement_tier?: string;
  /** False when the agent's Accessibility service is off; absent from older agents. */
  accessibility_on?: boolean | null;
  /** Apps the Device Owner tier keeps suspended. */
  paused_packages?: string[];
  /** What the agent could not enforce; absent from older agents. */
  enforcement_failures?: { code: string; package: string }[];
  /** Web filter state: active, consent_revoked, paused_other_vpn or off. Absent from older agents. */
  web_status?: string | null;
}

// docs/device-owner.md; "accessibility" (the standard setup) and older agents' "" show nothing.
const TIER_LABELS: Record<string, string> = {
  device_owner: "🔒 Device Owner",
  device_owner_inactive: "Device Owner, not active: unpair and pair again",
};

interface Zone {
  name: string;
  lat: number;
  lon: number;
  radius_m: number;
}

interface SosAlert {
  id: string;
  token: string;
  time: number;
  lat: number | null;
  lon: number | null;
}

interface DomainEntry {
  id: string;
  token: string;
  domain: string;
  count: number;
  time: number;
}

interface AppCatalogEntry {
  id: string;
  name: string;
  category: string;
  domains: string[];
}

interface AppSelection {
  blocked_apps: string[];
  blocked_categories: string[];
}

interface SkippedCounts {
  exception: number;
  cosmetic: number;
  regex: number;
  wildcard: number;
  options: number;
  path: number;
  ip_rule: number;
  invalid_domain: number;
  too_long: number;
  other: number;
}

interface ImportSample {
  line: number;
  reason: string;
  excerpt: string;
}

interface ImportReport {
  total_lines: number;
  accepted_block: number;
  skipped: Partial<SkippedCounts>;
  samples?: ImportSample[];
}

interface FilterSubscription {
  id: string;
  version: number;
  name: string;
  source_label: string;
  imported_at_ms: number;
  hash: string;
  enabled: boolean;
  blocked: string[];
  report: ImportReport;
}

interface FilterPreview {
  hash: string;
  size: number;
  blocked: number;
  duplicate_of: string | null;
  report: ImportReport;
}

interface NotificationEntry {
  package: string;
  count: number;
  muted: boolean;
  time: number;
}

interface GeofenceEvent {
  token: string;
  zone: string;
  entered: boolean;
  timestamp: number;
}

interface CallEntry {
  number: string;
  name: string;
  kind: string;
  time_ms: number;
  duration_s: number;
}

interface SmsEntry {
  address: string;
  kind: string;
  time_ms: number;
  blocked?: boolean;
}

interface Contact {
  name: string;
  number: string;
}

interface KeywordAlert {
  token: string;
  keyword: string;
  kind: string;
  app: string;
  address: string;
  time_ms: number;
}

interface Comms {
  calls: CallEntry[];
  sms: SmsEntry[];
  contacts: Contact[];
}

async function refreshPairingInfo() {
  const info = await invoke<PairingInfo>("get_pairing_info");
  const codeEl = document.querySelector("#pairing-code");
  const addrEl = document.querySelector("#pairing-address");
  if (codeEl) codeEl.textContent = info.code;
  if (addrEl) addrEl.textContent = `${info.lan_ip}:${info.port}`;
  const hostEl = document.querySelector<HTMLInputElement>("#remote-host");
  const keyEl = document.querySelector<HTMLInputElement>("#remote-key");
  const statusEl = document.querySelector("#remote-status");
  if (hostEl) hostEl.value = info.remote_host;
  // The key is write-only: the dashboard never sends it back.
  if (keyEl) keyEl.placeholder = info.remote_has_key ? "saved (blank keeps it)" : "auth key";
  if (statusEl) statusEl.textContent = info.remote_has_key ? "key saved" : "";
}

async function saveRemoteConfig() {
  const host = document.querySelector<HTMLInputElement>("#remote-host")?.value ?? "";
  const authKey = document.querySelector<HTMLInputElement>("#remote-key")?.value ?? "";
  const statusEl = document.querySelector("#remote-status");
  try {
    await invoke("set_remote_config", { host, authKey });
    const keyEl = document.querySelector<HTMLInputElement>("#remote-key");
    if (keyEl) keyEl.value = "";
    await refreshPairingInfo();
    if (statusEl) statusEl.textContent = host.trim() ? "saved" : "cleared";
  } catch (e) {
    if (statusEl) statusEl.textContent = `save failed: ${e}`;
  }
}

const MS_PER_MINUTE = 60_000;
const MS_PER_SECOND = 1_000;
const COORD_DECIMALS = 5;
const MAP_ZOOM = 17;
const MAX_LAT = 90;
const MAX_LON = 180;
const MINUTES_PER_DAY = 1440; // the dashboard refuses more, too (sync.rs)
const MAX_EVENTS_SHOWN = 20;
const AUTO_REFRESH_MS = 30_000;
// Tiga interval tanpa status berarti perangkat tidak terjangkau; tampilkan offline.
const OFFLINE_AFTER_SEC = 90;

function formatAge(seconds: number): string {
  if (seconds < 120) return `${seconds}s`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 120) return `${minutes}m`;
  return `${Math.round(minutes / 60)}h`;
}

interface LockStatus {
  configured: boolean;
  unlocked: boolean;
  retry_after_secs: number;
}

// sec3. The page only shows or hides; while locked, Rust refuses every command but the lock screen's.
const IDLE_LOCK_MS = 5 * MS_PER_MINUTE;
const ACTIVITY_EVENTS = ["pointerdown", "pointermove", "keydown", "wheel"];
let idleTimer: number | undefined;
let passphraseConfigured = false;

function byId<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`#${id} missing from index.html`);
  return el as T;
}

function dashboardShown(): boolean {
  return !(document.querySelector("main")?.hidden ?? true);
}

async function showLockScreen() {
  window.clearTimeout(idleTimer);
  const status = await invoke<LockStatus>("lock_status");
  if (status.unlocked) {
    showDashboard();
    return;
  }
  passphraseConfigured = status.configured;
  document.querySelector("main")!.hidden = true;
  byId("lock-screen").hidden = false;
  byId("lock-prompt").textContent = status.configured
    ? "Enter the dashboard passphrase."
    : "Create a passphrase for this dashboard. It will be asked every time the dashboard opens.";
  const confirm = byId<HTMLInputElement>("lock-confirm");
  confirm.hidden = status.configured;
  confirm.value = "";
  byId("lock-submit").textContent = status.configured ? "Unlock" : "Create passphrase";
  byId("lock-error").textContent =
    status.retry_after_secs > 0 ? `Too many wrong passphrases. Try again in ${status.retry_after_secs} s.` : "";
  const input = byId<HTMLInputElement>("lock-passphrase");
  input.value = "";
  input.focus();
}

function showDashboard() {
  byId("lock-screen").hidden = true;
  document.querySelector("main")!.hidden = false;
  refreshAll();
  resetIdleTimer();
}

function resetIdleTimer() {
  if (!dashboardShown()) return;
  window.clearTimeout(idleTimer);
  idleTimer = window.setTimeout(lockNow, IDLE_LOCK_MS);
}

interface Capabilities {
  location: boolean;
  comms: boolean;
  keywords: boolean;
  web: boolean;
  web_history: boolean;
  notifications: boolean;
  data_usage: boolean;
}

interface Capability {
  id: keyof Capabilities;
  name: string;
  collects: string;
  childSees: string;
}

// sec2: every sensitive feature is listed here with what it collects and what the child sees;
// turning one on always goes through confirmDisclosure first.
const CAPABILITIES: Capability[] = [
  {
    id: "location",
    name: "Location",
    collects:
      "The phone's location (GPS or network) on every sync, about every 30 seconds, plus enter/leave events for your zones.",
    childSees:
      "The agent's notice on the phone says you can see its location, and Android shows its own location indicator. Needs the agent app's location permission.",
  },
  {
    id: "comms",
    name: "Call & SMS log, contacts",
    collects:
      "Who called or texted and when, call durations, and the contact list. Never the text of a message and never call audio.",
    childSees:
      "The agent's notice on the phone says you can see the call & SMS log and contacts. Needs the agent app's call log, SMS and contacts permissions.",
  },
  {
    id: "keywords",
    name: "Keyword alerts",
    collects:
      "When a watched word is typed, shown on screen or arrives by SMS: the word, the app or SMS number, and the time. Never the surrounding text.",
    childSees: "The agent's notice on the phone says keyword alerts are on.",
  },
  {
    id: "web",
    name: "Web filter & history",
    collects:
      "The domains the phone looks up while the filter is on, with a visit count per domain. Never the page, path, query or content. Blocked domains come from your block list.",
    childSees:
      "Android shows the VPN key while the filter runs. Needs the one-time VPN consent on the phone.",
  },
  {
    id: "web_history",
    name: "Domain history",
    collects:
      "Only the domain name, the visit count and the time. Turn it off and blocking keeps working.",
    childSees: "Nothing extra beyond the web filter notice.",
  },
  {
    id: "notifications",
    name: "Notification summary",
    collects:
      "How many notifications each app posted and whether it is muted. Never the title, the text or anything inside a notification.",
    childSees:
      "Android's notification-access screen lists the agent app once you turn this on. Nothing inside a notification is read.",
  },
  {
    id: "data_usage",
    name: "Data usage per app",
    collects:
      "How many bytes each app used on mobile and Wi-Fi, per day. Never which sites or services the traffic reached.",
    childSees:
      "The agent's notice says data usage is counted per app. Android's own data usage screen shows the same totals. Needs the usage-access permission.",
  },
];

/** Opens [dialog]; resolves true only if its confirm button closed it (Cancel and Escape give false). */
function askToConfirm(dialog: HTMLDialogElement): Promise<boolean> {
  dialog.returnValue = "";
  dialog.showModal();
  return new Promise((resolve) =>
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "confirm"), { once: true }),
  );
}

/** Shows the disclosure for [c]; resolves true only if the parent confirms. */
function confirmDisclosure(c: Capability): Promise<boolean> {
  byId("disclosure-title").textContent = `Turn on ${c.name}?`;
  byId("disclosure-collects").textContent = c.collects;
  byId("disclosure-child").textContent = c.childSees;
  return askToConfirm(byId<HTMLDialogElement>("disclosure-dialog"));
}

/** Unpairing can't be undone from here, and on a Device Owner phone only a factory reset restores it. */
function confirmUnpair(d: PairedDevice, status: DeviceStatus | undefined): Promise<boolean> {
  byId("unpair-title").textContent = `Unpair ${d.device_name}?`;
  const released = d.release_code !== "";
  const rules = released
    ? "The phone stops following your rules at its next sync"
    : "An older dashboard paired this phone, so it keeps its last rules until it is paired again or the agent is removed";
  // No status yet (dashboard just started, phone away): the tier is unknown, so say what would happen.
  const tier = status?.enforcement_tier;
  const reset = "turning that on again needs a factory reset of the phone.";
  const deviceOwner = !released
    ? ""
    : tier === "device_owner"
      ? ` It also leaves Device Owner mode, and ${reset}`
      : !tier
        ? ` If it is in Device Owner mode, it also leaves it, and ${reset}`
        : "";
  byId("unpair-text").textContent =
    `${rules}, and its call log, alerts, location and usage history are deleted from this computer.${deviceOwner}`;
  return askToConfirm(byId<HTMLDialogElement>("unpair-dialog"));
}

async function refreshCapabilities() {
  const caps = await invoke<Capabilities>("get_capabilities");
  byId("capabilities-list").replaceChildren(
    ...CAPABILITIES.map((c) => {
      const on = caps[c.id];
      const li = document.createElement("li");
      li.textContent = `${c.name}: ${on ? "on" : "off"} `;
      const button = document.createElement("button");
      button.textContent = on ? "Turn off" : "Turn on…";
      button.addEventListener("click", async () => {
        if (!on && !(await confirmDisclosure(c))) return;
        await invoke("set_capability", { name: c.id, enabled: !on });
        refreshCapabilities();
      });
      li.append(button);
      return li;
    }),
  );
}

async function lockNow() {
  // An open dialog must not stay on screen over the lock screen; closing it cancels.
  document.querySelectorAll<HTMLDialogElement>("dialog[open]").forEach((dialog) => dialog.close());
  // Fails only if Rust is already locked, which is where this is going anyway.
  await invoke("lock_dashboard").catch(() => undefined);
  await showLockScreen();
}

async function submitLockForm(event: SubmitEvent) {
  event.preventDefault();
  const input = byId<HTMLInputElement>("lock-passphrase");
  const error = byId("lock-error");
  const passphrase = input.value;
  try {
    if (passphraseConfigured) {
      await invoke("unlock_dashboard", { passphrase });
    } else {
      if (passphrase !== byId<HTMLInputElement>("lock-confirm").value) {
        error.textContent = "The two passphrases differ.";
        return;
      }
      await invoke("create_passphrase", { passphrase });
    }
  } catch (e) {
    error.textContent = String(e);
    input.value = "";
    return;
  }
  input.value = "";
  showDashboard();
}

async function changePassphrase() {
  const current = byId<HTMLInputElement>("passphrase-current");
  const replacement = byId<HTMLInputElement>("passphrase-new");
  const repeat = byId<HTMLInputElement>("passphrase-repeat");
  const result = byId("passphrase-change-result");
  if (replacement.value !== repeat.value) {
    result.textContent = "The two new passphrases differ.";
    return;
  }
  try {
    await invoke("change_passphrase", { current: current.value, replacement: replacement.value });
    result.textContent = "Passphrase changed.";
  } catch (e) {
    result.textContent = String(e);
  }
  current.value = "";
  replacement.value = "";
  repeat.value = "";
}

function describeStatus(status: DeviceStatus | undefined): string {
  if (!status) return "no status yet";
  const usageMin = Math.round(status.usage_today_ms / MS_PER_MINUTE);
  const ageSec = Math.max(0, Math.round(Date.now() / MS_PER_SECOND - status.timestamp));
  const loc = status.location;
  const zones = status.zones ?? [];
  const locationNote =
    status.location_status === "no_permission"
      ? "⚠️ location permission denied"
      : status.location_status === "disabled"
        ? "⚠️ location is off"
        : "";
  const webNote =
    status.web_status === "consent_revoked"
      ? "⚠️ web filter consent revoked"
      : status.web_status === "paused_other_vpn"
        ? "⚠️ web filter paused (another VPN)"
        : status.web_status === "active"
          ? "🛡️ web filter on"
          : "";
  return [
    status.foreground_package,
    `${usageMin}m used today`,
    loc
      ? `📍 ${loc.lat.toFixed(COORD_DECIMALS)}, ${loc.lon.toFixed(COORD_DECIMALS)} (±${Math.round(loc.accuracy_m)} m)`
      : "",
    loc && loc.trusted === false ? "⚠️ mock location" : "",
    locationNote,
    webNote,
    zones.length > 0 ? `in ${zones.join(", ")}` : "",
    TIER_LABELS[status.enforcement_tier ?? ""] ?? "",
    status.accessibility_on === false
      ? status.enforcement_tier === "device_owner"
        ? "⚠️ Accessibility off: apps with a time limit are paused, websites are not blocked"
        : "⚠️ Accessibility off: app blocking, time limits and website blocking are off"
      : "",
    (status.paused_packages ?? []).length > 0 ? `⏸ paused: ${(status.paused_packages ?? []).join(", ")}` : "",
    (status.enforcement_failures ?? []).length > 0
      ? `⚠️ failed: ${(status.enforcement_failures ?? [])
          .map((failure) => (failure.package ? `${failure.code} (${failure.package})` : failure.code))
          .join(", ")}`
      : "",
    ageSec > OFFLINE_AFTER_SEC ? `⚠️ offline, last sync ${formatAge(ageSec)} ago` : `updated ${ageSec}s ago`,
  ]
    .filter((part) => part !== "")
    .join(" — ");
}

function fillReportList(selector: string, lines: string[]) {
  const listEl = document.querySelector(selector);
  if (!listEl) return;
  listEl.replaceChildren(
    ...(lines.length ? lines : ["Nothing yet."]).map((line) => {
      const li = document.createElement("li");
      li.textContent = line;
      return li;
    }),
  );
}

async function refreshReport() {
  const select = document.querySelector<HTMLSelectElement>("#report-device");
  if (!select) return;
  const devices = await invoke<PairedDevice[]>("list_paired_devices");
  const chosen = select.value;
  select.replaceChildren(...devices.map((d) => new Option(d.device_name, d.token)));
  select.value = devices.some((d) => d.token === chosen) ? chosen : (devices[0]?.token ?? "");
  const token = select.value;
  if (!token) {
    for (const id of ["#report-usage", "#report-data-usage", "#report-categories", "#report-alerts"]) {
      fillReportList(id, ["Pair a device first."]);
    }
    return;
  }
  const [usage, dataUsage, categories, alerts] = await Promise.all([
    invoke<Record<string, number>>("get_weekly_report", { token }),
    invoke<DataUsageEntry[]>("get_data_usage", { token }),
    invoke<Record<string, number>>("get_blocked_categories", { token }),
    invoke<KeywordAlert[]>("get_keyword_alerts"),
  ]);
  fillReportList(
    "#report-usage",
    Object.entries(usage)
      .sort((a, b) => b[1] - a[1])
      .slice(0, 20)
      .map(([app, ms]) => `${app}: ${formatDuration(ms)}`),
  );
  fillReportList(
    "#report-data-usage",
    dataUsage.map(
      (entry) =>
        `${entry.package}: ${formatBytes(entry.mobile_bytes)} mobile, ${formatBytes(
          entry.wifi_bytes,
        )} Wi-Fi`,
    ),
  );
  fillReportList(
    "#report-categories",
    topCategories(categories).map((entry) => `${entry.category}: ${entry.count}`),
  );
  fillReportList(
    "#report-alerts",
    alerts
      .filter((alert) => alert.token === token)
      .slice(0, 20)
      .map(
        (alert) =>
          `${new Date(alert.time_ms).toLocaleString()} · ${alert.keyword} · ${alert.app} (${alert.kind})`,
      ),
  );
}

function mapUrl(loc: DeviceLocation): string {
  return `https://www.openstreetmap.org/?mlat=${loc.lat}&mlon=${loc.lon}#map=${MAP_ZOOM}/${loc.lat}/${loc.lon}`;
}

interface DataUsageEntry {
  package: string;
  mobile_bytes: number;
  wifi_bytes: number;
  time_ms: number;
}

interface LocationEntry {
  token: string;
  lat: number;
  lon: number;
  accuracy_m: number;
  time_ms: number;
  trusted: boolean;
}

async function refreshLocationMap() {
  const svg = document.querySelector<SVGSVGElement>("#location-map");
  const select = document.querySelector<HTMLSelectElement>("#map-device");
  const note = document.querySelector("#map-permission");
  if (!svg || !select || !note) return;
  const [devices, statuses, zones] = await Promise.all([
    invoke<PairedDevice[]>("list_paired_devices"),
    invoke<DeviceStatus[]>("list_device_status"),
    invoke<Zone[]>("get_zones"),
  ]);
  const chosen = select.value;
  select.replaceChildren(
    new Option("All devices", ""),
    ...devices.map((d) => new Option(d.device_name, d.token)),
  );
  select.value = devices.some((d) => d.token === chosen) ? chosen : "";
  const token = select.value || null;
  const history = await invoke<LocationEntry[]>("list_location_history", { token });

  const shown = statuses.filter((s) => !token || s.token === token);
  const denied = shown.filter((s) => s.location_status === "no_permission");
  const off = shown.filter((s) => s.location_status === "disabled");
  note.textContent = denied.length
    ? "⚠️ location permission denied"
    : off.length
      ? "⚠️ location is off"
      : history.length
        ? `${history.length} stored samples`
        : "No location samples yet";

  const points = history
    .map((h) => ({ lat: h.lat, lon: h.lon }))
    .concat(zones.map((z) => ({ lat: z.lat, lon: z.lon })))
    .concat(shown.flatMap((s) => (s.location ? [{ lat: s.location.lat, lon: s.location.lon }] : [])));
  svg.replaceChildren();
  if (points.length === 0) {
    const text = document.createElementNS("http://www.w3.org/2000/svg", "text");
    text.setAttribute("x", "20");
    text.setAttribute("y", "30");
    text.textContent = "Nothing to show on the map yet.";
    svg.appendChild(text);
    return;
  }
  const latMin = Math.min(...points.map((p) => p.lat));
  const latMax = Math.max(...points.map((p) => p.lat));
  const lonMin = Math.min(...points.map((p) => p.lon));
  const lonMax = Math.max(...points.map((p) => p.lon));
  const padLat = Math.max((latMax - latMin) * 0.15, 0.002);
  const padLon = Math.max((lonMax - lonMin) * 0.15, 0.002);
  const x = (lon: number) => 20 + ((lon - lonMin + padLon) / (lonMax - lonMin + 2 * padLon)) * 360;
  const y = (lat: number) => 20 + ((latMax + padLat - lat) / (latMax - latMin + 2 * padLat)) * 220;

  const ns = "http://www.w3.org/2000/svg";
  for (const zone of zones) {
    if (token && !shown.some((s) => s.token === token)) continue;
    const circle = document.createElementNS(ns, "circle");
    circle.setAttribute("cx", String(x(zone.lon)));
    circle.setAttribute("cy", String(y(zone.lat)));
    circle.setAttribute("r", String(Math.max(4, (zone.radius_m / 111_320) * 220)));
    circle.setAttribute("fill", "none");
    circle.setAttribute("stroke", "#3b82f6");
    circle.setAttribute("stroke-dasharray", "4 3");
    const title = document.createElementNS(ns, "title");
    title.textContent = `Safe zone: ${zone.name}`;
    circle.appendChild(title);
    svg.appendChild(circle);
  }
  if (history.length > 1) {
    const line = document.createElementNS(ns, "polyline");
    line.setAttribute("points", history.map((h) => `${x(h.lon)},${y(h.lat)}`).join(" "));
    line.setAttribute("fill", "none");
    line.setAttribute("stroke", "#6b7280");
    line.setAttribute("stroke-width", "1.5");
    svg.appendChild(line);
  }
  for (const sample of history.slice(0, 200)) {
    const dot = document.createElementNS(ns, "circle");
    dot.setAttribute("cx", String(x(sample.lon)));
    dot.setAttribute("cy", String(y(sample.lat)));
    dot.setAttribute("r", "2");
    dot.setAttribute("fill", sample.trusted ? "#6b7280" : "#f59e0b");
    const title = document.createElementNS(ns, "title");
    title.textContent = `${new Date(sample.time_ms).toLocaleString()}${sample.trusted ? "" : " (mock location)"}`;
    dot.appendChild(title);
    svg.appendChild(dot);
  }
  for (const status of shown) {
    if (!status.location) continue;
    const dot = document.createElementNS(ns, "circle");
    dot.setAttribute("cx", String(x(status.location.lon)));
    dot.setAttribute("cy", String(y(status.location.lat)));
    dot.setAttribute("r", "5");
    dot.setAttribute("fill", status.location.trusted === false ? "#f59e0b" : "#16a34a");
    const title = document.createElementNS(ns, "title");
    title.textContent = `Last location${status.location.trusted === false ? " (mock)" : ""}`;
    dot.appendChild(title);
    svg.appendChild(dot);
  }
}

async function refreshDeviceList() {
  const [devices, statuses] = await Promise.all([
    invoke<PairedDevice[]>("list_paired_devices"),
    invoke<DeviceStatus[]>("list_device_status"),
  ]);
  const listEl = document.querySelector("#device-list");
  if (!listEl) return;
  listEl.replaceChildren();
  if (devices.length === 0) {
    const li = document.createElement("li");
    li.textContent = "No devices paired yet";
    listEl.appendChild(li);
    return;
  }
  listEl.append(
    ...devices.map((d) => {
      const status = statuses.find((s) => s.token === d.token);
      const li = document.createElement("li");
      li.textContent = `${d.device_name} — ${describeStatus(status)} `;
      const loc = status?.location;
      if (loc) {
        const mapBtn = document.createElement("button");
        mapBtn.textContent = "Map";
        mapBtn.addEventListener("click", () => openUrl(mapUrl(loc)));
        li.appendChild(mapBtn);
      }
      const unpairBtn = document.createElement("button");
      unpairBtn.textContent = "Unpair";
      unpairBtn.addEventListener("click", async () => {
        if (!(await confirmUnpair(d, status))) return;
        try {
          await invoke("unpair_device", { token: d.token });
        } catch (e) {
          unpairBtn.textContent = "Unpair (failed, try again)";
          unpairBtn.title = String(e);
          return;
        }
        // Its history is gone from disk; take it off the manual-refresh views too.
        refreshDeviceList();
        refreshWeeklyReport();
        refreshComms();
      });
      li.appendChild(unpairBtn);
      return li;
    }),
  );
}

async function refreshSilentMode() {
  const active = await invoke<boolean>("get_silent_mode");
  const button = document.querySelector<HTMLButtonElement>("#silent-mode-btn");
  const status = document.querySelector("#silent-mode-status");
  if (button) button.textContent = active ? "Turn off" : "Turn on";
  if (status) status.textContent = active ? "On, consent recorded." : "Off.";
}

async function refreshAuditLog() {
  const entries = await invoke<
    { action: string; actor: string; summary: string; time_ms: number }[]
  >("get_audit_log", { limit: 50 });
  const listEl = document.querySelector("#audit-log-list");
  if (!listEl) return;
  listEl.replaceChildren(
    ...entries.map((entry) => {
      const li = document.createElement("li");
      li.textContent = `${new Date(entry.time_ms).toLocaleString()} · ${entry.action} · ${
        entry.summary
      } (${entry.actor})`;
      return li;
    }),
  );
}

async function refreshExceptionRequests() {
  const requests = await invoke<
    { id: string; package: string; reason: string; time_ms: number; token: string }[]
  >("get_exception_requests");
  const listEl = document.querySelector("#exception-requests-list");
  if (!listEl) return;
  listEl.replaceChildren();
  if (requests.length === 0) {
    const li = document.createElement("li");
    li.textContent = "No pending requests.";
    listEl.appendChild(li);
    return;
  }
  listEl.append(
    ...requests.map((request) => {
      const li = document.createElement("li");
      const label = `${request.package || "unknown app"} · ${request.reason} · ${new Date(
        request.time_ms,
      ).toLocaleString()} `;
      const approve = document.createElement("button");
      approve.textContent = "Allow 15 min";
      approve.addEventListener("click", async () => {
        try {
          await invoke("decide_exception_request", {
            id: request.id,
            approve: true,
            minutes: 15,
          });
        } finally {
          refreshExceptionRequests();
          refreshBlockedApps();
        }
      });
      const reject = document.createElement("button");
      reject.textContent = "Reject";
      reject.addEventListener("click", async () => {
        try {
          await invoke("decide_exception_request", {
            id: request.id,
            approve: false,
            minutes: 0,
          });
        } finally {
          refreshExceptionRequests();
        }
      });
      li.textContent = label;
      li.append(approve, reject);
      return li;
    }),
  );
}

async function refreshBlockedApps() {
  const packages = await invoke<string[]>("get_blocked_apps");
  const exceptions = await invoke<{ package: string; expires_at_ms: number }[]>(
    "get_app_exceptions",
  );
  const listEl = document.querySelector("#blocked-apps-list");
  if (!listEl) return;
  listEl.replaceChildren();
  listEl.append(
    ...packages.map((pkg) => {
      const li = document.createElement("li");
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", async () => {
        await invoke("set_blocked_apps", { packages: packages.filter((p) => p !== pkg) });
        refreshBlockedApps();
      });
      const allowBtn = document.createElement("button");
      allowBtn.textContent = "Allow 15 min";
      allowBtn.addEventListener("click", async () => {
        await invoke("grant_app_exception", { package: pkg, minutes: 15 });
        refreshBlockedApps();
      });
      const active = exceptions.find((e) => e.package === pkg && e.expires_at_ms > Date.now());
      li.textContent = active
        ? `${pkg} (allowed until ${new Date(active.expires_at_ms).toLocaleTimeString()}) `
        : `${pkg} `;
      li.append(allowBtn, removeBtn);
      return li;
    }),
  );
}

async function refreshBlockedDomains() {
  const domains = await invoke<string[]>("get_blocked_domains");
  const listEl = document.querySelector("#blocked-domains-list");
  if (!listEl) return;
  listEl.replaceChildren();
  listEl.append(
    ...domains.map((domain) => {
      const li = document.createElement("li");
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", async () => {
        await invoke("set_blocked_domains", { domains: domains.filter((d) => d !== domain) });
        refreshBlockedDomains();
      });
      li.textContent = `${domain} `;
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

const APP_CATEGORIES = ["social", "video", "games", "messaging", "education", "other"] as const;

function appIndex(apps: AppCatalogEntry[]): Map<string, AppCatalogEntry> {
  const index = new Map<string, AppCatalogEntry>();
  for (const app of apps) {
    for (const domain of app.domains) {
      const existing = index.get(domain);
      if (!existing || app.id < existing.id) index.set(domain, app);
    }
  }
  return index;
}

function appForDomain(
  domain: string,
  index: Map<string, AppCatalogEntry>,
): AppCatalogEntry | undefined {
  const host = domain.trim().toLowerCase().replace(/\.$/, "");
  if (!host) return undefined;
  let start = 0;
  while (start < host.length) {
    const hit = index.get(host.slice(start));
    if (hit) return hit;
    const dot = host.indexOf(".", start);
    if (dot < 0) return undefined;
    start = dot + 1;
  }
  return undefined;
}

function setAppStatus(text: string) {
  const el = document.querySelector("#app-catalog-status");
  if (el) el.textContent = text;
}

async function saveAppSelection(selection: AppSelection) {
  try {
    await invoke("set_app_selection", { selection });
  } catch (e) {
    setAppStatus(String(e));
  }
  await refreshAppCatalog();
}

async function refreshAppCatalog() {
  const [apps, custom, selection] = await Promise.all([
    invoke<AppCatalogEntry[]>("list_apps"),
    invoke<AppCatalogEntry[]>("list_custom_apps"),
    invoke<AppSelection>("get_app_selection"),
  ]);
  const customIds = new Set(custom.map((app) => app.id));
  const known = new Set(apps.map((app) => app.id));
  const unknown = selection.blocked_apps.filter((id) => !known.has(id));

  const categoryEl = document.querySelector("#app-category-toggles");
  if (categoryEl) {
    categoryEl.replaceChildren(
      ...APP_CATEGORIES.map((category) => {
        const label = document.createElement("label");
        const box = document.createElement("input");
        box.type = "checkbox";
        box.checked = selection.blocked_categories.includes(category);
        box.addEventListener("change", () => {
          const categories = new Set(selection.blocked_categories);
          if (box.checked) categories.add(category);
          else categories.delete(category);
          void saveAppSelection({ ...selection, blocked_categories: [...categories] });
        });
        label.append(box, ` ${category}`);
        return label;
      }),
    );
  }

  const select = document.querySelector<HTMLSelectElement>("#custom-app-category");
  if (select && select.options.length === 0) {
    select.append(...APP_CATEGORIES.map((category) => new Option(category, category)));
  }

  const listEl = document.querySelector("#app-catalog-list");
  if (listEl) {
    listEl.replaceChildren(
      ...apps.map((app) => {
        const li = document.createElement("li");
        const label = document.createElement("label");
        const box = document.createElement("input");
        box.type = "checkbox";
        box.checked = selection.blocked_apps.includes(app.id);
        box.addEventListener("change", () => {
          const ids = new Set(selection.blocked_apps);
          if (box.checked) ids.add(app.id);
          else ids.delete(app.id);
          void saveAppSelection({ ...selection, blocked_apps: [...ids] });
        });
        label.append(box, ` ${app.name} (${app.category})`);
        li.append(label, " ", document.createTextNode(app.domains.join(", ")));
        if (customIds.has(app.id)) {
          const remove = document.createElement("button");
          remove.textContent = "Remove";
          remove.addEventListener("click", async () => {
            try {
              await invoke("delete_custom_app", { id: app.id });
              await refreshAppCatalog();
            } catch (e) {
              setAppStatus(String(e));
            }
          });
          li.append(" ", remove);
        }
        return li;
      }),
    );
  }

  setAppStatus(unknown.length ? `Unknown app ids: ${unknown.join(", ")}` : "");
}

const SKIP_REASONS = [
  "exception",
  "cosmetic",
  "regex",
  "wildcard",
  "options",
  "path",
  "ip_rule",
  "invalid_domain",
  "too_long",
  "other",
] as const;

function skipSummary(report: ImportReport): string {
  const skipped = report.skipped ?? {};
  const details = SKIP_REASONS.filter((reason) => (skipped[reason] ?? 0) > 0).map(
    (reason) => `${reason} ${skipped[reason]}`,
  );
  const total = Math.max(0, report.total_lines - report.accepted_block);
  return `${report.accepted_block} accepted, ${total} skipped${details.length ? ` (${details.join(", ")})` : ""}`;
}

function setFilterStatus(text: string) {
  const el = document.querySelector("#filter-status");
  if (el) el.textContent = text;
}

function renderFilterPreview(preview: FilterPreview | null) {
  const el = document.querySelector("#filter-preview");
  if (!el) return;
  if (!preview) {
    el.replaceChildren();
    return;
  }
  const lines = [
    `${skipSummary(preview.report)} · ${preview.blocked} unique domains · ${preview.size} bytes`,
  ];
  if (preview.duplicate_of) {
    lines.push(`Already imported as ${preview.duplicate_of}. Import will ask to replace.`);
  }
  for (const sample of (preview.report.samples ?? []).slice(0, 20)) {
    lines.push(`line ${sample.line} [${sample.reason}] ${sample.excerpt}`);
  }
  const pre = document.createElement("pre");
  pre.textContent = lines.join("\n");
  el.replaceChildren(pre);
}

async function refreshFilterSubscriptions() {
  const [subscriptions, payloadSize] = await Promise.all([
    invoke<FilterSubscription[]>("list_filter_subscriptions"),
    invoke<number>("rules_payload_size"),
  ]);
  const listEl = document.querySelector("#filter-list");
  if (listEl) {
    listEl.replaceChildren(
      ...subscriptions.map((sub) => {
        const li = document.createElement("li");
        const box = document.createElement("input");
        box.type = "checkbox";
        box.checked = sub.enabled;
        box.addEventListener("change", async () => {
          try {
            await invoke("set_filter_subscription_enabled", { id: sub.id, enabled: box.checked });
          } catch (e) {
            setFilterStatus(String(e));
          }
          await refreshFilterSubscriptions();
        });
        const remove = document.createElement("button");
        remove.textContent = "Remove";
        remove.addEventListener("click", async () => {
          try {
            await invoke("delete_filter_subscription", { id: sub.id });
          } catch (e) {
            setFilterStatus(String(e));
          }
          await refreshFilterSubscriptions();
        });
        li.append(
          box,
          ` ${sub.name} (${sub.id}) · ${sub.blocked.length} domains · ${skipSummary(sub.report)} · ${sub.source_label} `,
          remove,
        );
        return li;
      }),
    );
  }
  const sizeEl = document.querySelector("#rules-size");
  if (sizeEl) {
    sizeEl.textContent =
      payloadSize > 1024 * 1024
        ? `Rules payload is ${(payloadSize / (1024 * 1024)).toFixed(1)} MiB.`
        : "";
  }
}

interface CallRules {
  blocked: string[];
  allowed: string[];
  allowed_only: boolean;
}

/** The number as typed, or null if it isn't one: digits, spaces, + ( ) - only, and at least 3 digits. */
function phoneNumber(raw: string): string | null {
  const n = raw.trim().replace(/\s+/g, " ");
  return /^[+\d\s()-]+$/.test(n) && (n.match(/\d/g)?.length ?? 0) >= 3 ? n : null;
}

async function saveCallRules(rules: CallRules) {
  await invoke("set_call_rules", { rules });
  refreshCallRules();
}

function renderNumbers(selector: string, numbers: string[], remove: (n: string) => void) {
  const listEl = document.querySelector(selector);
  if (!listEl) return;
  listEl.replaceChildren(
    ...numbers.map((n) => {
      const li = document.createElement("li");
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", () => remove(n));
      li.textContent = `${n} `;
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

async function refreshCallRules() {
  const rules = await invoke<CallRules>("get_call_rules");
  renderNumbers("#call-blocked-list", rules.blocked, (n) =>
    saveCallRules({ ...rules, blocked: rules.blocked.filter((b) => b !== n) }),
  );
  renderNumbers("#call-allowed-list", rules.allowed, (n) =>
    saveCallRules({ ...rules, allowed: rules.allowed.filter((a) => a !== n) }),
  );
  const only = document.querySelector<HTMLInputElement>("#call-allowed-only");
  if (only) only.checked = rules.allowed_only;
  const warning = document.querySelector<HTMLElement>("#call-allowed-warning");
  if (warning) warning.hidden = !(rules.allowed_only && rules.allowed.length === 0);
}

interface DowntimeSchedule {
  active: boolean;
  days: string[];
  start_minute: number;
  end_minute: number;
}

const WEEKDAY_NAMES: Record<string, string> = {
  mon: "Mon",
  tue: "Tue",
  wed: "Wed",
  thu: "Thu",
  fri: "Fri",
  sat: "Sat",
  sun: "Sun",
};

function minutesOf(value: string): number | null {
  const match = /^(\d{2}):(\d{2})$/.exec(value);
  if (!match) return null;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  return hours <= 23 && minutes <= 59 ? hours * 60 + minutes : null;
}

function minuteLabel(minute: number): string {
  return `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;
}

async function saveDowntime(downtime: DowntimeSchedule[]) {
  try {
    await invoke("set_downtime", { downtime });
  } catch (e) {
    alert(String(e));
  }
  refreshDowntime();
}

async function refreshDowntime() {
  const downtime = await invoke<DowntimeSchedule[]>("get_downtime");
  const listEl = document.querySelector("#downtime-list");
  if (!listEl) return;
  listEl.replaceChildren(
    ...downtime.map((schedule, index) => {
      const li = document.createElement("li");
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", () => saveDowntime(downtime.filter((_, i) => i !== index)));
      const days = schedule.days.map((d) => WEEKDAY_NAMES[d] ?? d).join(", ") || "No days";
      const state = schedule.active ? "" : " (inactive)";
      li.textContent = `${days} ${minuteLabel(schedule.start_minute)}-${minuteLabel(schedule.end_minute)}${state} `;
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

async function saveAlwaysAllowed(packages: string[]) {
  await invoke("set_always_allowed", { packages });
  refreshAlwaysAllowed();
}

async function refreshAlwaysAllowed() {
  const packages = await invoke<string[]>("get_always_allowed");
  const listEl = document.querySelector("#always-allowed-list");
  if (!listEl) return;
  listEl.replaceChildren(
    ...packages.map((pkg) => {
      const li = document.createElement("li");
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", () => saveAlwaysAllowed(packages.filter((p) => p !== pkg)));
      li.textContent = `${pkg} `;
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

async function refreshKeywords() {
  const keywords = await invoke<string[]>("get_keywords");
  const listEl = document.querySelector("#keywords-list");
  if (!listEl) return;
  listEl.replaceChildren();
  listEl.append(
    ...keywords.map((keyword) => {
      const li = document.createElement("li");
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", async () => {
        await invoke("set_keywords", { keywords: keywords.filter((k) => k !== keyword) });
        refreshKeywords();
      });
      li.textContent = `${keyword} `;
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

function describeKeywordAlert(a: KeywordAlert, who: string): string {
  const word = `"${a.keyword}"`;
  const what = (() => {
    switch (a.kind) {
      case "typed":
        return `typed ${word} in ${a.app}`;
      case "seen":
        return `saw ${word} in ${a.app}`;
      case "sms-received":
        return `got an SMS with ${word} from ${a.address}`;
      case "sms-sent":
        return `sent an SMS with ${word} to ${a.address}`;
      default:
        return `${word} (${a.kind})`;
    }
  })();
  return `${new Date(a.time_ms).toLocaleString()} — ${who} ${what}`;
}

async function refreshKeywordAlerts() {
  const [alerts, devices] = await Promise.all([
    invoke<KeywordAlert[]>("get_keyword_alerts"),
    invoke<PairedDevice[]>("list_paired_devices"),
  ]);
  const listEl = document.querySelector("#keyword-alerts-list");
  if (!listEl) return;
  listEl.replaceChildren();
  const names = new Map(devices.map((d) => [d.token, d.device_name]));
  const recent = alerts.slice(0, MAX_EVENTS_SHOWN); // stored newest first
  const lines =
    recent.length === 0
      ? ["No keyword alerts yet"]
      : recent.map((a) => describeKeywordAlert(a, names.get(a.token) ?? "unpaired device"));
  listEl.append(
    ...lines.map((line) => {
      const li = document.createElement("li");
      li.textContent = line;
      return li;
    }),
  );
}

async function refreshTimeLimits() {
  const limits = await invoke<Record<string, number>>("get_time_limits");
  const listEl = document.querySelector("#time-limits-list");
  if (!listEl) return;
  listEl.replaceChildren();
  listEl.append(
    ...Object.entries(limits).map(([pkg, minutes]) => {
      const li = document.createElement("li");
      li.textContent = `${pkg} — ${minutes} min/day `;
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", async () => {
        const current = await invoke<Record<string, number>>("get_time_limits");
        delete current[pkg];
        // A failed save leaves the limit listed: the refresh shows what the phone gets.
        await invoke("set_time_limits", { limits: current }).finally(refreshTimeLimits);
      });
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

async function refreshZones() {
  const zones = await invoke<Zone[]>("get_zones");
  const listEl = document.querySelector("#zones-list");
  if (!listEl) return;
  listEl.replaceChildren();
  listEl.append(
    ...zones.map((zone) => {
      const li = document.createElement("li");
      li.textContent = `${zone.name} — ${zone.lat.toFixed(COORD_DECIMALS)}, ${zone.lon.toFixed(COORD_DECIMALS)}, radius ${zone.radius_m} m `;
      const removeBtn = document.createElement("button");
      removeBtn.textContent = "Remove";
      removeBtn.addEventListener("click", async () => {
        await invoke("set_zones", { zones: zones.filter((z) => z.name !== zone.name) });
        refreshZones();
      });
      li.appendChild(removeBtn);
      return li;
    }),
  );
}

async function refreshGeofenceEvents() {
  const [events, devices] = await Promise.all([
    invoke<GeofenceEvent[]>("get_geofence_events"),
    invoke<PairedDevice[]>("list_paired_devices"),
  ]);
  const listEl = document.querySelector("#geofence-events-list");
  if (!listEl) return;
  listEl.replaceChildren();
  const names = new Map(devices.map((d) => [d.token, d.device_name]));
  const recent = events.slice(-MAX_EVENTS_SHOWN).reverse(); // newest first
  if (recent.length === 0) {
    const li = document.createElement("li");
    li.textContent = "No geofence events yet";
    listEl.appendChild(li);
    return;
  }
  listEl.append(
    ...recent.map((e) => {
      const li = document.createElement("li");
      const when = new Date(e.timestamp * MS_PER_SECOND).toLocaleString();
      const who = names.get(e.token) ?? "unpaired device";
      li.textContent = `${when} — ${who} ${e.entered ? "entered" : "left"} ${e.zone}`;
      return li;
    }),
  );
}

const MINUTES_PER_HOUR = 60;
const MAX_REPORT_APPS = 12;

type WeeklyUsage = Record<string, number>;

function formatHm(ms: number): string {
  const min = Math.round(ms / MS_PER_MINUTE);
  const h = Math.floor(min / MINUTES_PER_HOUR);
  const m = min % MINUTES_PER_HOUR;
  return h > 0 ? `${h}h ${m}m` : `${m}m`;
}

function renderDeviceReport(name: string, weekly: WeeklyUsage): HTMLElement[] {
  const heading = document.createElement("h3");
  heading.textContent = name;
  const apps = Object.entries(weekly)
    .sort((a, b) => b[1] - a[1])
    .slice(0, MAX_REPORT_APPS);
  if (apps.length === 0) {
    const empty = document.createElement("p");
    empty.textContent = "No activity recorded yet";
    return [heading, empty];
  }
  const list = document.createElement("ul");
  list.append(
    ...apps.map(([pkg, ms]) => {
      const li = document.createElement("li");
      li.textContent = `${pkg} — ${formatHm(ms)}`;
      return li;
    }),
  );
  return [heading, list];
}

/** Fills `selector` with one rendered block per paired device, or a placeholder. */
async function renderPerDevice(selector: string, render: (d: PairedDevice) => Promise<HTMLElement[]>) {
  const container = document.querySelector(selector);
  if (!container) return;
  const devices = await invoke<PairedDevice[]>("list_paired_devices");
  const blocks = await Promise.all(devices.map(render));
  container.replaceChildren();
  if (devices.length === 0) {
    const empty = document.createElement("p");
    empty.textContent = "No devices paired yet";
    container.appendChild(empty);
    return;
  }
  container.append(...blocks.flat());
}

async function refreshSos() {
  const [alerts, devices] = await Promise.all([
    invoke<SosAlert[]>("get_sos_alerts"),
    invoke<PairedDevice[]>("list_paired_devices"),
  ]);
  const banner = document.querySelector<HTMLElement>("#sos-banner");
  const listEl = document.querySelector("#sos-list");
  if (!banner || !listEl) return;
  banner.hidden = alerts.length === 0;
  const names = new Map(devices.map((d) => [d.token, d.device_name]));
  listEl.replaceChildren(
    ...alerts.map((alert) => {
      const li = document.createElement("li");
      const when = new Date(alert.time * MS_PER_SECOND).toLocaleString();
      const where =
        alert.lat !== null && alert.lon !== null
          ? ` at ${alert.lat.toFixed(COORD_DECIMALS)}, ${alert.lon.toFixed(COORD_DECIMALS)}`
          : "";
      li.textContent = `${when} — ${names.get(alert.token) ?? "unpaired device"}${where} `;
      const dismissBtn = document.createElement("button");
      dismissBtn.textContent = "Dismiss";
      dismissBtn.setAttribute(
        "aria-label",
        `Dismiss SOS from ${names.get(alert.token) ?? "unpaired device"} at ${when}`,
      );
      dismissBtn.addEventListener("click", async () => {
        await invoke("dismiss_sos", { id: alert.id });
        refreshSos();
      });
      li.appendChild(dismissBtn);
      return li;
    }),
  );
}

async function refreshEmergencyContact() {
  const input = document.querySelector<HTMLInputElement>("#emergency-contact");
  if (!input || document.activeElement === input) return;
  input.value = await invoke<string>("get_emergency_contact");
}

async function refreshNotifications() {
  const entries = await invoke<NotificationEntry[]>("get_notifications");
  const listEl = document.querySelector("#notification-list");
  if (!listEl) return;
  listEl.replaceChildren(
    ...entries.slice(0, 100).map((entry) => {
      const li = document.createElement("li");
      const when = new Date(entry.time).toLocaleString();
      li.textContent = `${when} — ${entry.package} ×${entry.count}${entry.muted ? " (muted)" : ""}`;
      return li;
    }),
  );
}

async function refreshDomainHistory() {
  const [entries, devices, apps] = await Promise.all([
    invoke<DomainEntry[]>("list_domain_history"),
    invoke<PairedDevice[]>("list_paired_devices"),
    invoke<AppCatalogEntry[]>("list_apps"),
  ]);
  const listEl = document.querySelector("#domain-history-list");
  if (!listEl) return;
  const names = new Map(devices.map((d) => [d.token, d.device_name]));
  const appByDomain = appIndex(apps);
  listEl.replaceChildren(
    ...entries.slice(0, 100).map((entry) => {
      const li = document.createElement("li");
      const when = new Date(entry.time).toLocaleString();
      const app = appForDomain(entry.domain, appByDomain);
      const appLabel = app ? ` [${app.name}]` : "";
      li.textContent = `${when} — ${names.get(entry.token) ?? "unpaired device"} — ${entry.domain}${appLabel} ×${entry.count} `;
      const deleteBtn = document.createElement("button");
      deleteBtn.textContent = "Delete";
      deleteBtn.addEventListener("click", async () => {
        await invoke("delete_domain_entry", { id: entry.id });
        refreshDomainHistory();
  refreshNotifications();
      });
      li.appendChild(deleteBtn);
      return li;
    }),
  );
}

async function clearDomainHistory() {
  if (!confirm("Clear the web history of every paired phone?")) return;
  const devices = await invoke<PairedDevice[]>("list_paired_devices");
  for (const d of devices) await invoke("clear_domain_history", { token: d.token });
  await refreshDomainHistory();
}

async function runBackup(importing: boolean) {
  const path = document.querySelector<HTMLInputElement>("#backup-path")?.value ?? "";
  const passphrase = document.querySelector<HTMLInputElement>("#backup-passphrase")?.value ?? "";
  const status = document.querySelector("#backup-status");
  if (!path.trim() || !passphrase) {
    if (status) status.textContent = "path and passphrase are required";
    return;
  }
  try {
    if (importing) {
      const report = await invoke("import_state", { path, passphrase });
      if (status) status.textContent = `imported: ${JSON.stringify(report)}`;
      await refreshAll();
    } else {
      await invoke("export_state", { path, passphrase });
      if (status) status.textContent = "exported";
    }
  } catch (e) {
    if (status) status.textContent = `failed: ${e}`;
  }
}

async function refreshWeeklyReport() {
  await renderPerDevice("#weekly-report", (d) =>
    invoke<WeeklyUsage>("get_weekly_report", { token: d.token }).then((weekly) =>
      renderDeviceReport(d.device_name, weekly),
    ),
  );
}

const SECONDS_PER_MINUTE = 60;

function describeCall(c: CallEntry): string {
  const who = c.name ? `${c.name} ${c.number}` : c.number || "unknown number";
  const minutes = Math.floor(c.duration_s / SECONDS_PER_MINUTE);
  const length = c.duration_s > 0 ? `, ${minutes}m ${c.duration_s % SECONDS_PER_MINUTE}s` : "";
  return `${new Date(c.time_ms).toLocaleString()} — ${c.kind} ${who}${length}`;
}

function describeSms(s: SmsEntry): string {
  const direction = s.kind === "sent" ? "to" : "from";
  const blocked = s.blocked ? " (blocked number)" : "";
  return `${new Date(s.time_ms).toLocaleString()} — ${s.kind} ${direction} ${s.address}${blocked}`;
}

/** Collapsed by default, so a long log or contact list doesn't bury the page. */
function detailsList(title: string, lines: string[]): HTMLElement {
  const details = document.createElement("details");
  const summary = document.createElement("summary");
  summary.textContent = `${title} (${lines.length})`;
  const list = document.createElement("ul");
  list.append(
    ...lines.map((line) => {
      const li = document.createElement("li");
      li.textContent = line;
      return li;
    }),
  );
  details.append(summary, list);
  return details;
}

function renderComms(name: string, comms: Comms): HTMLElement[] {
  const heading = document.createElement("h3");
  heading.textContent = name;
  return [
    heading,
    detailsList("Calls", comms.calls.map(describeCall)),
    detailsList("SMS", comms.sms.map(describeSms)),
    detailsList("Contacts", comms.contacts.map((c) => `${c.name} — ${c.number}`)),
  ];
}

async function refreshComms() {
  await renderPerDevice("#comms-report", (d) =>
    invoke<Comms>("get_comms", { token: d.token }).then((comms) => renderComms(d.device_name, comms)),
  );
}

function refreshAll() {
  refreshPairingInfo();
  refreshDeviceList();
  refreshCapabilities();
  refreshBlockedApps();
  refreshExceptionRequests();
  refreshAuditLog();
  refreshLocationMap();
  refreshReport();
  refreshSilentMode();
  refreshBlockedDomains();
  refreshAppCatalog();
  refreshFilterSubscriptions();
  refreshKeywords();
  refreshKeywordAlerts();
  refreshCallRules();
  refreshDowntime();
  refreshAlwaysAllowed();
  refreshTimeLimits();
  refreshZones();
  refreshGeofenceEvents();
  refreshSos();
  refreshEmergencyContact();
  refreshDomainHistory();
  refreshNotifications();
  refreshWeeklyReport();
  // Manual refresh only, like the weekly report: re-rendering would close
  // whichever list the parent has open.
  refreshComms();
}

// A change the dashboard could not save is refused there and stays out of force:
// say so, whichever form it came from, instead of failing silently.
window.addEventListener("unhandledrejection", (e) => {
  const banner = byId("save-error");
  banner.textContent = String(e.reason);
  banner.hidden = false;
  setTimeout(() => (banner.hidden = true), 10_000);
});

window.addEventListener("DOMContentLoaded", () => {
  showLockScreen();
  byId<HTMLFormElement>("lock-form").addEventListener("submit", submitLockForm);
  byId("lock-btn").addEventListener("click", lockNow);
  byId("passphrase-change-btn").addEventListener("click", changePassphrase);
  for (const name of ACTIVITY_EVENTS) document.addEventListener(name, resetIdleTimer, { passive: true });
  document.querySelector("#refresh-btn")?.addEventListener("click", refreshAll);
  document.querySelector("#remote-save")?.addEventListener("click", saveRemoteConfig);
  document.querySelector("#domain-history-clear")?.addEventListener("click", clearDomainHistory);
  document.querySelector("#backup-export")?.addEventListener("click", () => runBackup(false));
  document.querySelector("#backup-import")?.addEventListener("click", () => runBackup(true));
  document.querySelector("#map-device")?.addEventListener("change", () => refreshLocationMap());
  document.querySelector("#report-device")?.addEventListener("change", () => refreshReport());
  document.querySelector("#silent-mode-btn")?.addEventListener("click", async () => {
    const active = await invoke<boolean>("get_silent_mode");
    await invoke("set_silent_mode", { enabled: !active });
    refreshSilentMode();
    refreshAuditLog();
  });
  document.querySelector("#map-clear-history")?.addEventListener("click", async () => {
    const select = document.querySelector<HTMLSelectElement>("#map-device");
    const token = select?.value;
    if (!token) return;
    if (!confirm("Delete this device's stored location history? Export a backup first if you need it.")) {
      return;
    }
    try {
      await invoke("clear_location_history", { token });
    } finally {
      refreshLocationMap();
    }
  });
  document.querySelector("#retention-save")?.addEventListener("click", async () => {
    const kind = document.querySelector<HTMLSelectElement>("#retention-kind")?.value;
    const days = Number(document.querySelector<HTMLInputElement>("#retention-days")?.value);
    const status = document.querySelector("#retention-status");
    try {
      await invoke("set_retention_days", { kind, days });
      if (status) status.textContent = `Saved: ${kind} kept ${days} days.`;
    } catch (e) {
      if (status) status.textContent = String(e);
    }
  });
  document.querySelector("#retention-prune")?.addEventListener("click", async () => {
    const status = document.querySelector("#retention-status");
    try {
      const removed = await invoke<number>("prune_records");
      if (status) status.textContent = `Pruned ${removed} old records.`;
    } catch (e) {
      if (status) status.textContent = String(e);
    }
  });
  document.querySelector("#delete-all-records")?.addEventListener("click", async () => {
    const status = document.querySelector("#retention-status");
    if (!confirm("Delete all stored child data? Export a backup first. This cannot be undone.")) return;
    try {
      const removed = await invoke<number>("delete_all_records");
      if (status) status.textContent = `Deleted ${removed} records.`;
    } catch (e) {
      if (status) status.textContent = String(e);
    }
  });
  // Location, geofence events and keyword alerts change with every device sync; keep them live.
  setInterval(() => {
    if (!dashboardShown()) return;
    refreshDeviceList();
    refreshGeofenceEvents();
    refreshKeywordAlerts();
    refreshSos();
    refreshDomainHistory();
  refreshNotifications();
  }, AUTO_REFRESH_MS);
  document.querySelector("#emergency-contact-save")?.addEventListener("click", async () => {
    const input = document.querySelector<HTMLInputElement>("#emergency-contact");
    if (!input) return;
    try {
      await invoke("set_emergency_contact", { number: input.value });
    } catch (e) {
      input.setCustomValidity(String(e));
      input.reportValidity();
      input.setCustomValidity("");
      return;
    }
    refreshEmergencyContact();
  });
  document.querySelector("#zone-add-btn")?.addEventListener("click", async () => {
    const nameInput = document.querySelector<HTMLInputElement>("#zone-name-input");
    const latInput = document.querySelector<HTMLInputElement>("#zone-lat-input");
    const lonInput = document.querySelector<HTMLInputElement>("#zone-lon-input");
    const radiusInput = document.querySelector<HTMLInputElement>("#zone-radius-input");
    if (!nameInput || !latInput || !lonInput || !radiusInput) return;
    const name = nameInput.value.trim();
    // valueAsNumber is NaN for an empty field and NaN fails every comparison,
    // so a blank coordinate is rejected instead of silently becoming 0.
    const lat = latInput.valueAsNumber;
    const lon = lonInput.valueAsNumber;
    const radius = radiusInput.valueAsNumber;
    const valid = name !== "" && Math.abs(lat) <= MAX_LAT && Math.abs(lon) <= MAX_LON && radius > 0;
    if (!valid) return;
    const current = await invoke<Zone[]>("get_zones");
    // Zones are identified by name, so re-adding a name moves that zone.
    const zones = [...current.filter((z) => z.name !== name), { name, lat, lon, radius_m: radius }];
    await invoke("set_zones", { zones });
    nameInput.value = "";
    latInput.value = "";
    lonInput.value = "";
    radiusInput.value = "";
    refreshZones();
  });
  document.querySelector("#block-app-add-btn")?.addEventListener("click", async () => {
    const input = document.querySelector<HTMLInputElement>("#block-app-input");
    if (!input) return;
    const pkg = input.value.trim();
    if (!pkg) return;
    const current = await invoke<string[]>("get_blocked_apps");
    if (!current.includes(pkg)) {
      await invoke("set_blocked_apps", { packages: [...current, pkg] });
    }
    input.value = "";
    refreshBlockedApps();
  });
  document.querySelector("#block-domain-add-btn")?.addEventListener("click", async () => {
    const input = document.querySelector<HTMLInputElement>("#block-domain-input");
    if (!input) return;
    const raw = input.value.trim().toLowerCase();
    const domain = raw.startsWith("www.") ? raw.slice("www.".length) : raw;
    if (!domain) return;
    const current = await invoke<string[]>("get_blocked_domains");
    if (!current.includes(domain)) {
      await invoke("set_blocked_domains", { domains: [...current, domain] });
    }
    input.value = "";
    refreshBlockedDomains();
  });
  document.querySelector("#custom-app-save-btn")?.addEventListener("click", async () => {
    const idInput = document.querySelector<HTMLInputElement>("#custom-app-id");
    const nameInput = document.querySelector<HTMLInputElement>("#custom-app-name");
    const categoryInput = document.querySelector<HTMLSelectElement>("#custom-app-category");
    const domainsInput = document.querySelector<HTMLInputElement>("#custom-app-domains");
    if (!idInput || !nameInput || !categoryInput || !domainsInput) return;
    const domains = domainsInput.value
      .split(/[,\n]/)
      .map((d) => d.trim())
      .filter(Boolean);
    try {
      await invoke("save_custom_app", {
        entry: {
          id: idInput.value.trim(),
          name: nameInput.value.trim(),
          category: categoryInput.value,
          domains,
        },
      });
    } catch (e) {
      setAppStatus(String(e));
      return;
    }
    idInput.value = "";
    nameInput.value = "";
    domainsInput.value = "";
    setAppStatus("App saved.");
    await refreshAppCatalog();
  });
  document.querySelector("#app-catalog-export-btn")?.addEventListener("click", async () => {
    const area = document.querySelector<HTMLTextAreaElement>("#app-catalog-json");
    if (!area) return;
    try {
      area.value = await invoke<string>("export_app_catalog");
      setAppStatus("Catalog exported.");
    } catch (e) {
      setAppStatus(String(e));
    }
  });
  document.querySelector("#app-catalog-import-btn")?.addEventListener("click", async () => {
    const area = document.querySelector<HTMLTextAreaElement>("#app-catalog-json");
    if (!area || !area.value.trim()) return;
    try {
      const count = await invoke<number>("import_app_catalog", { json: area.value });
      setAppStatus(`Imported ${count} app(s).`);
      await refreshAppCatalog();
    } catch (e) {
      setAppStatus(String(e));
    }
  });
  document.querySelector("#filter-preview-btn")?.addEventListener("click", async () => {
    const path = document.querySelector<HTMLInputElement>("#filter-path")?.value.trim();
    if (!path) return;
    try {
      renderFilterPreview(await invoke<FilterPreview>("preview_filter_import", { path }));
      setFilterStatus("");
    } catch (e) {
      renderFilterPreview(null);
      setFilterStatus(String(e));
    }
  });
  document.querySelector("#filter-apply-btn")?.addEventListener("click", async () => {
    const path = document.querySelector<HTMLInputElement>("#filter-path")?.value.trim();
    const name = document.querySelector<HTMLInputElement>("#filter-name")?.value.trim();
    if (!path || !name) {
      setFilterStatus("Path and name are required.");
      return;
    }
    try {
      const preview = await invoke<FilterPreview>("preview_filter_import", { path });
      renderFilterPreview(preview);
      let replace = false;
      if (preview.duplicate_of) {
        replace = confirm(`Already imported as ${preview.duplicate_of}. Replace it?`);
        if (!replace) return;
      }
      const sub = await invoke<FilterSubscription>("apply_filter_import", {
        path,
        name,
        replace,
      });
      setFilterStatus(`Imported ${sub.name} (${sub.id}).`);
      await refreshFilterSubscriptions();
    } catch (e) {
      setFilterStatus(String(e));
    }
  });
  document.querySelector("#keyword-add-btn")?.addEventListener("click", async () => {
    const input = document.querySelector<HTMLInputElement>("#keyword-input");
    if (!input) return;
    // Case and spacing don't matter to the phone's matcher, so store one form and catch duplicates.
    const keyword = input.value.trim().replace(/\s+/g, " ").toLowerCase();
    if (!keyword) return;
    const current = await invoke<string[]>("get_keywords");
    if (!current.includes(keyword)) {
      await invoke("set_keywords", { keywords: [...current, keyword] });
    }
    input.value = "";
    refreshKeywords();
  });
  for (const [buttonSel, inputSel, list] of [
    ["#call-block-btn", "#call-blocked-input", "blocked"],
    ["#call-allow-btn", "#call-allowed-input", "allowed"],
  ] as const) {
    const input = document.querySelector<HTMLInputElement>(inputSel);
    input?.addEventListener("input", () => input.setCustomValidity(""));
    document.querySelector(buttonSel)?.addEventListener("click", async () => {
      if (!input) return;
      const number = phoneNumber(input.value);
      if (!number) {
        input.setCustomValidity("Enter a phone number: digits, spaces, +, (, ) and - only");
        input.reportValidity();
        return;
      }
      const rules = await invoke<CallRules>("get_call_rules");
      if (!rules[list].includes(number)) await saveCallRules({ ...rules, [list]: [...rules[list], number] });
      input.value = "";
    });
  }
  document.querySelector<HTMLInputElement>("#call-allowed-only")?.addEventListener("change", async (e) => {
    const rules = await invoke<CallRules>("get_call_rules");
    await saveCallRules({ ...rules, allowed_only: (e.target as HTMLInputElement).checked });
  });
  document.querySelector("#downtime-add-btn")?.addEventListener("click", async () => {
    const start = document.querySelector<HTMLInputElement>("#downtime-start");
    const end = document.querySelector<HTMLInputElement>("#downtime-end");
    const active = document.querySelector<HTMLInputElement>("#downtime-active");
    const days = [...document.querySelectorAll<HTMLInputElement>("#downtime-days input:checked")].map(
      (input) => input.value,
    );
    const startMinute = start?.value ? minutesOf(start.value) : null;
    const endMinute = end?.value ? minutesOf(end.value) : null;
    if (startMinute == null || endMinute == null) {
      alert("Pick a start and an end time.");
      return;
    }
    if (startMinute === endMinute) {
      alert("Start and end must differ.");
      return;
    }
    if (days.length === 0) {
      alert("Pick at least one day.");
      return;
    }
    const downtime = await invoke<DowntimeSchedule[]>("get_downtime");
    await saveDowntime([
      ...downtime,
      { active: active?.checked ?? true, days, start_minute: startMinute, end_minute: endMinute },
    ]);
  });
  document.querySelector("#always-allowed-btn")?.addEventListener("click", async () => {
    const input = document.querySelector<HTMLInputElement>("#always-allowed-input");
    const pkg = input?.value.trim();
    if (!pkg) return;
    const packages = await invoke<string[]>("get_always_allowed");
    if (!packages.includes(pkg)) await saveAlwaysAllowed([...packages, pkg]);
    if (input) input.value = "";
  });
  const pkgInput = document.querySelector<HTMLInputElement>("#time-limit-pkg-input");
  const minInput = document.querySelector<HTMLInputElement>("#time-limit-min-input");
  for (const input of [pkgInput, minInput]) input?.addEventListener("input", () => input.setCustomValidity(""));
  document.querySelector("#time-limit-add-btn")?.addEventListener("click", async () => {
    if (!pkgInput || !minInput) return;
    const refuse = (input: HTMLInputElement, message: string) => {
      input.setCustomValidity(message);
      input.reportValidity();
    };
    const pkg = pkgInput.value.trim();
    // valueAsNumber is NaN for an empty field; Number("") would be 0, a whole-day block nobody chose.
    const minutes = minInput.valueAsNumber;
    if (!pkg) return refuse(pkgInput, "Enter the app's package name, e.g. com.instagram.android");
    // Whole minutes within a day: 0.4 would round to a whole-day block, and a huge number overflows the phone's Int.
    if (!Number.isInteger(minutes) || minutes < 0 || minutes > MINUTES_PER_DAY) {
      return refuse(minInput, `Enter whole minutes per day, 0 to ${MINUTES_PER_DAY} (0 blocks the app all day)`);
    }
    const current = await invoke<Record<string, number>>("get_time_limits");
    try {
      await invoke("set_time_limits", { limits: { ...current, [pkg]: minutes } });
    } catch (e) {
      return refuse(minInput, String(e));
    }
    pkgInput.value = "";
    minInput.value = "";
    refreshTimeLimits();
  });
});
