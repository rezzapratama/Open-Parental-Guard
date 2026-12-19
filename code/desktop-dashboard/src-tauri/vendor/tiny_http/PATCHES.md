# Patches to tiny_http 0.12.0

Vendored from crates.io (MIT OR Apache-2.0, licenses alongside) because 0.12.0 is the
latest release and these are not fixed upstream. Every change is marked
`open-parental-guard patch` in the source.

- `src/util/equal_reader.rs`: an unread request body is discarded in 8 KiB chunks and at
  most 64 KiB, instead of allocating the whole declared size at once. A forged
  `Content-Length: 18446744073709551615` used to abort the process.
- `src/connection.rs`, `src/lib.rs`: every accepted socket gets a 10 s read and write
  timeout, and at most 64 connections are served at once (more are closed on arrival), so
  stalled or flooding clients can't hold threads and file descriptors for good.
- `src/client.rs`: a request or header line over 8 KiB, or more than 100 headers, ends
  the connection. Upstream buffered them without limit, and bytes that keep coming never
  trip the read timeout.
- `src/lib.rs`: a failed `accept` is logged and listening goes on. Upstream stopped the
  server, which a client resetting its connection before it is accepted causes on
  Windows (`WSAECONNRESET`).
- `Cargo.toml`, `src/ssl/rustls.rs`: rustls 0.23 + rustls-pemfile 2 instead of 0.21,
  which has unpatched RUSTSEC-2026-0346, RUSTSEC-2026-0349 and rustls-webpki
  RUSTSEC-2026-0098/0099/0104 (0.21 pulls rustls-webpki 0.101). Dev-dependencies removed.

Drop this copy for an upstream release that fixes all of these.
