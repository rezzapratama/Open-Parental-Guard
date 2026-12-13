package org.openparentalguard.agent.service

import android.app.admin.DeviceAdminReceiver

/**
 * The admin component `dpm set-device-owner` names (docs/device-owner.md). It needs
 * no callbacks: DeviceOwnerTier applies the tier's policies on every sync tick.
 */
class GuardAdminReceiver : DeviceAdminReceiver()
