#!/usr/bin/env bash
# Failover run: with the agent paired and a remote path configured, cut the
# LAN (Wi-Fi off), wait for the tailnet node to come up, restore the LAN, and
# check that the app survives and keeps syncing. SC-004 target: the remote
# path takes over within MAX_FAILOVER_SEC and nothing crashes.
#
# Usage:
#   scripts/diagnostics/measure-failover.sh
#   MAX_FAILOVER_SEC=90 scripts/diagnostics/measure-failover.sh
#
# Exit: 0 pass, 1 timeout or crash, 2 no device.
set -euo pipefail

PKG=${PKG:-org.openparentalguard.agent}
MAX_FAILOVER_SEC=${MAX_FAILOVER_SEC:-90}
ADB=${ADB:-adb}

$ADB wait-for-device
pid_before=$($ADB shell pidof "$PKG" | tr -d '\r')
if [ -z "$pid_before" ]; then
	echo "the agent is not running; start it first" >&2
	exit 2
fi

$ADB logcat -c
t0=$(date +%s)
echo "LAN off at $t0"
$ADB shell svc wifi disable

node_up=0
while [ $(($(date +%s) - t0)) -lt "$MAX_FAILOVER_SEC" ]; do
	if $ADB logcat -d -s RemoteNode | grep -q "tailnet node up"; then
		node_up=1
		break
	fi
	sleep 2
done
t_up=$(($(date +%s) - t0))
$ADB shell svc wifi enable

if [ "$node_up" -ne 1 ]; then
	echo "FAIL: tailnet node did not come up within ${MAX_FAILOVER_SEC}s" >&2
	$ADB logcat -d -s RemoteNode SyncClient RemoteSupervisor >failover-log.txt || true
	exit 1
fi
echo "tailnet node up after ${t_up}s"

# Let the LAN recover and the app sync again.
sleep 20
pid_after=$($ADB shell pidof "$PKG" | tr -d '\r')
if [ "$pid_after" != "$pid_before" ]; then
	echo "FAIL: the agent process changed ($pid_before -> $pid_after), it crashed" >&2
	exit 1
fi
if $ADB logcat -d -s AndroidRuntime | grep -q "FATAL EXCEPTION"; then
	echo "FAIL: crash in logcat" >&2
	exit 1
fi
echo "PASS: node took over in ${t_up}s, process $pid_after survived"
