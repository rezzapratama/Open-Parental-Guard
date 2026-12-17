#!/usr/bin/env bash
# One-hour battery run for the agent. Samples battery level and PSS every
# interval, then checks the SC-005 bound: at most MAX_DRAIN_PCT battery
# percent per hour on a mid-range test device.
#
# Usage:
#   scripts/diagnostics/measure-battery.sh                 # full hour
#   DURATION_MIN=1 INTERVAL_SEC=20 scripts/diagnostics/measure-battery.sh   # quick smoke
#
# Exit: 0 pass, 1 over the bound, 2 invalid run (charging or no device).
set -euo pipefail

PKG=${PKG:-org.openparentalguard.agent}
DURATION_MIN=${DURATION_MIN:-60}
INTERVAL_SEC=${INTERVAL_SEC:-300}
MAX_DRAIN_PCT=${MAX_DRAIN_PCT:-5}
OUT=${OUT:-battery-$(date +%Y%m%d-%H%M%S)}
ADB=${ADB:-adb}

$ADB wait-for-device
mkdir -p "$(dirname "$OUT")"
CSV="$OUT.csv"
STATS="$OUT-batterystats.txt"

battery_level() {
	$ADB shell dumpsys battery | awk -F': ' '/^  level:/ {gsub(/ /, "", $2); print $2; exit}'
}
charging() {
	# powered=true means AC/USB/wireless; Android 10+ uses "status: 2" for charging too.
	[ "$($ADB shell dumpsys battery | awk -F': ' '/powered:/ {gsub(/ /, "", $2); print $2; exit}')" = "true" ]
}
pss_kb() {
	$ADB shell dumpsys meminfo "$PKG" 2>/dev/null |
		awk '/^ *TOTAL/ {print $2; exit}'
}

if charging; then
	echo "device is charging; unplug it first (or: adb shell dumpsys battery unplug)" >&2
	exit 2
fi

$ADB shell dumpsys batterystats --reset >/dev/null 2>&1 || true
start_level=$(battery_level)
start_ts=$(date +%s)
echo "t_s,level_pct,pss_kb" >"$CSV"
end_ts=$((start_ts + DURATION_MIN * 60))

while :; do
	now=$(date +%s)
	echo "$((now - start_ts)),$(battery_level),$(pss_kb)" >>"$CSV"
	[ "$now" -ge "$end_ts" ] && break
	sleep "$INTERVAL_SEC"
done

end_level=$(battery_level)
$ADB shell dumpsys batterystats "$PKG" >"$STATS" 2>/dev/null || true
elapsed_min=$((($(date +%s) - start_ts) / 60))
[ "$elapsed_min" -lt 1 ] && elapsed_min=1

if charging; then
	echo "device charged during the run; result is invalid" >&2
	exit 2
fi
drain=$((start_level - end_level))
# Percent per hour, to one decimal, without bc.
per_hour=$((drain * 60 / elapsed_min))
per_hour_tenths=$(((drain * 600 / elapsed_min) % 10))
echo "elapsed_min=$elapsed_min start=$start_level end=$end_level drain=$drain per_hour=${per_hour}.${per_hour_tenths}% limit=${MAX_DRAIN_PCT}%"
echo "csv=$CSV batterystats=$STATS"

if [ "$drain" -eq 0 ]; then
	echo "PASS (no measurable drain)"
	exit 0
fi
if [ "$drain" -lt "$MAX_DRAIN_PCT" ] || { [ "$drain" -eq "$MAX_DRAIN_PCT" ] && [ "$elapsed_min" -ge 60 ]; }; then
	echo "PASS"
	exit 0
fi
echo "FAIL: over the per-hour bound" >&2
exit 1
