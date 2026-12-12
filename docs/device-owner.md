# Device Owner mode (optional, stronger)

The standard setup (Accessibility + Usage Access) works on any phone but a child
can undo it: uninstall the agent, force-stop it, clear its data or boot into safe
mode. Device Owner mode closes those doors. It is opt-in and only possible on a
phone that has **no accounts yet**, which in practice means a phone that was just
factory-reset.

## What it adds

Once the agent is device owner **and** paired with a dashboard:

- the agent can't be uninstalled, force-stopped or have its data cleared;
- safe mode (which starts no third-party apps) is turned off;
- factory reset from Settings and adding another user are turned off;
- blocked apps, and apps past their daily limit, are suspended: their icons
  grey out and opening one shows "Paused by your parent" instead. A limit's
  suspension ends at midnight, or within 30 seconds of you raising or removing
  the limit. Settings is never suspended, so Accessibility can always be
  turned back on;
- the date, time and time zone are set to automatic and can't be changed, so
  moving the clock can't start the day's screen time over. On Android 8.0 and
  8.1 only the date and time are locked: picking another time zone can still
  start the day's count over, even though the agent turns automatic time zone
  back on within 30 seconds.

The dashboard's device list shows **Device Owner** for such a phone, and the
apps it keeps paused.

The child can still turn off the agent's Accessibility service in Settings.
The dashboard warns you, on the device and with a desktop notification, and
the phone keeps every app with a time limit suspended until it is back on,
since nothing would stop them at their limit. Blocked apps stay suspended.
Website blocking and on-screen keyword alerts need Accessibility and stop
meanwhile; keyword alerts from SMS keep working.

## Set it up

1. Factory-reset the child's phone. In the setup wizard, **skip adding a Google
   account** (you add it at step 5).
2. Enable Developer options and USB debugging, connect the phone to a computer
   with `adb`, and install the agent: `adb install app-debug.apk`.
3. Make the agent device owner:

   ```bash
   adb shell dpm set-device-owner org.openparentalguard.agent/.service.GuardAdminReceiver
   ```

   Android refuses if any account is on the phone ("already some accounts on
   the device"): remove them or start again from step 1.
4. Open the agent, pair it with the dashboard, and grant its permissions as usual.
   Its protections switch on within 30 seconds of pairing.
5. Add the Google account and turn USB debugging off.

## Undo it

Press **Unpair** on the dashboard. The next time the phone reaches the dashboard,
it lifts every rule and protection, stops being device owner and forgets the
pairing. The agent is then an ordinary app you can uninstall. A phone that is
away when you unpair it is released when it next connects.

Only the dashboard that paired the phone can do this: at pairing it gives the
phone a release code that the phone never sends anywhere, and the phone lets go
only when that dashboard shows the code back. A paired phone also pairs again
only with the same dashboard (checked by its certificate), so no one can take
it over and release it from another one. A phone paired by an older
dashboard (without a code) shows **Device Owner, not active**: unpair it, then pair
it again to switch the protections on.

If the dashboard is lost, the only way back is a factory reset from the phone's
recovery menu (power + volume keys), which Settings can't block.
