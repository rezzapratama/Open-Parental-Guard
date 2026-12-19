> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Message content access (T042)

Status: design only. No message body is collected today.

## Goal

Let a parent read one message body only after the dashboard credential and the
child's consent, while keeping the body out of long-term storage. Metadata
(sender, time, duration, kind) stays always visible. This follows FR-045 to
FR-047 and FR-052.

## Current state

- The Android agent records notification counts per app and call/SMS metadata:
  number, time, duration, kind, and message length. It never stores the text.
- `SmsMeta` has no text field. `NotificationMeta` has no title or body.
- The dashboard lock is the parent credential. Every command that changes or
  reveals data is gated on it (`lock::command_allowed`).
- Metadata records live in the encrypted `opg-core` storage with a 30-day
  retention default.

Because no body exists on the parent side, there is nothing to reveal yet.

## Options

1. **Never collect bodies.** Safest and simplest. The parent sees metadata only.
2. **Reveal one message on request.** The child reads the body only when a
   signed, short-lived request arrives, then sends it once.
3. **Continuous body sync.** Rejected: it creates a long-term archive of
   private conversations and a large breach surface.

Option 2 is the design below. Option 1 remains the fallback if the request flow
cannot be made narrow.

## Proposed flow (option 2)

1. Parent unlocks the dashboard and selects one metadata row.
2. Dashboard creates a `ContentRequest`:
   `{ id, kind: "sms" | "notification", record_id, requested_at_ms, expires_at_ms }`.
   TTL is 5 minutes. Only one request per device is pending.
3. Request travels to the child in the next `/rules` payload as an additive
   field. Older agents ignore it.
4. Child validates the request: unexpired, id matches a stored metadata record,
   parent consent for content is active, and the device is paired.
5. Child reads exactly that one message, caps it at 4 KiB, and queues a
   `ContentResult` with the request id. The body is never written to disk on
   the child.
6. Next `/status` push carries the result. The dashboard stores it in memory
   only, shows it behind the unlocked screen, and writes an audit entry:
   `content.reveal`, request id, kind, and time. The entry never contains the
   body.
7. Result is dropped after view, on lock, or after 10 minutes. No export.

## Safety rules

- One message per request, one pending request per device.
- No bulk request, no range request, no search over bodies.
- Refuse when consent is missing, revoked, or the request expired.
- Refuse when the record does not belong to the asking device.
- Never log bodies. Audit only the request id and outcome.
- The 30-day retention applies to metadata, not to revealed bodies.
- The child sees the same request in its log, so the action is not hidden.

## Wire additions (additive)

`/rules` request object:

```json
"content_request": {
  "id": "req_01",
  "kind": "sms",
  "record_id": "sms:...",
  "requested_at_ms": 0,
  "expires_at_ms": 300000
}
```

`/status` result object:

```json
"content_result": {
  "id": "req_01",
  "ok": true,
  "text": "...",
  "truncated": false
}
```

Both fields are optional. Old agents ignore the request. The dashboard ignores
results it did not ask for.

## Work breakdown

1. `opg-core/src/events/content.rs`: request validation, TTL, consent gate,
   length cap, and audit-safe summary. Tests: expired request refused, missing
   consent refused, body never part of the audit entry.
2. Dashboard: per-row "Reveal" button, in-memory result panel, audit entry.
3. Android: read the request from rules, fetch one message, queue one result,
   delete it after the push.
4. Tests: no reveal without unlock, no reveal without consent, second request
   refused while one is pending, result dropped on lock.

## Recommendation

Ship step 1 and the dashboard gate first. Keep body collection off until the
child side can be tested on a real device with SMS and notification access.
