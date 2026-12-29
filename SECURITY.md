# Security

## Reporting

Report security issues privately through a GitHub Security Advisory
(<https://github.com/badhope/aquapilot/security/advisories/new>) or directly to
the maintainer. Do not open a public issue for anything exploitable before a
fix is available.

## Supported version

Only the latest semantic version on `main` (currently the `v0.2.x` line) is
supported. There are no long-term support branches.

## Threat model (Rust V2)

AquaPilot is a single-binary simulation, AI decision-support and industrial
control plane. The default configuration is intended for **loopback / trusted
lab use**; it is not a certified safety instrumented system (SIS). Before any
non-local deployment:

| Concern | Current state |
|---|---|
| Network exposure | Default bind is `127.0.0.1:5173`. Authentication is **off by default** for local development. Any non-loopback deployment must enable auth (`AQUAPILOT_TOKENS` or `AQUAPILOT_API_TOKEN`) and terminate TLS at a reverse proxy. |
| Authentication | Static Bearer tokens compared as SHA-256 digests in constant time (`subtle`): `AQUAPILOT_TOKENS` accepts comma-separated `token:role` entries; `AQUAPILOT_API_TOKEN` is a single admin-token shortcut. Since v0.2.27, opt-in local accounts (`AQUAPILOT_ACCOUNTS=1`) add `/api/v1/auth/{register,login,me,logout}`: Argon2id password hashes in SQLite, 30-day `aqs_...` session tokens stored only as SHA-256 digests, email recorded without verification, new accounts fixed as `operator`. Static tokens are checked first and remain for operations/admin. Unknown-role entries fall back to `viewer`. |
| Authorization (RBAC) | `guest` (opt-in `AQUAPILOT_GUEST_READ=1` with accounts) may call GET reads only; `viewer` reads data and probes models; `operator` (registered accounts and operator tokens) runs experiments, studies, AI cycles, field confirmations, writes and the three read-only POST compute endpoints (AI explain, plan preview, topology validate); `admin` additionally reads the hash-chained write audit (`/api/v1/industrial/audit`) and administrative operations. Guest write attempts return 401; insufficient roles return 403. Mutating endpoints are rate-limited per subject (`AQUAPILOT_RATE_LIMIT_PER_MIN`, default 30/min) by a `governor` GCRA keyed limiter with periodic stale-key pruning, plus per-identifier login limiting; login/register email validation uses `email_address` with required TLD and no display text/domain literals. |
| Transport | HTTP + Server-Sent Events (SSE); since v0.2.28 gzip negotiation for HTML/JSON (`Vary: accept-encoding`), console `ETag` + `304` revalidation, SSE explicitly excluded from compression. There is no built-in TLS listener; put Caddy/Nginx/Envoy in front for any non-loopback use. The browser console keeps static Bearer tokens in `sessionStorage` and the local-account session token in `localStorage` (30-day TTL, cleared on logout), and uses `fetch` + `ReadableStream` for SSE (never `EventSource` query-string tokens). |
| Input limits | JSON request bodies are capped at **64 KiB** (`DefaultBodyLimit`); oversized bodies return RFC 9457 `application/problem+json` (`PAYLOAD_TOO_LARGE`). All IDs, cursors, enum values and numeric controls are validated server-side. |
| Security headers | `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer`, `Permissions-Policy: camera=(), microphone=(), geolocation=()`, and a restrictive CSP. The single-file offline console intentionally requires `'unsafe-inline'` for its embedded scripts/styles and `data:`/`blob:` for embedded textures. |
| Field / PLC writes | Five explicit policies: `simulation` (default), `read_only`, `dry_run`, `auto_with_guardrails`, `manual_confirm`. Real gateways are used only when `AQUAPILOT_GATEWAY_CONFIG` is explicitly configured; otherwise an in-process mock gateway is used. Writes pass whitelisting, point-quality, hard bounds, rate limits, interlocks, EKF and asset-state gates, two-stage hash-chained audit (`intent` before write, `result`/rollback after), and a persistent emergency-stop latch. The independent field dead-man watchdog latches emergency stop when an armed heartbeat goes stale. Any failure fails closed. |
| MQTT TLS | Optional real MQTT TLS uses `rumqttc` plus a pinned rustls `ClientConfig` with CA, optional mTLS (PEM cert/key/CA parsed with `rustls-pki-types`) and SHA-256 server-certificate pins (hex decoded with `hex`). For production MQTT, configure `ca_cert_path` and/or `server_cert_pins`; do not rely on public roots alone (see accepted upstream risk below). |
| OPC UA / Modbus | Real Modbus TCP (`tokio-modbus`) and OPC UA (`async-opcua`) paths are opt-in and fail closed when configuration or connectivity is missing. Security profile/mode validation rejects inconsistent settings. Real gateway/PLC commissioning is a site responsibility. |
| AI models | No model endpoint configured ⇒ deterministic local evidence rules (`local-evidence`). A local OpenAI-compatible endpoint (`AQUAPILOT_LOCAL_MODEL_URL`) needs no key; local classification uses the WHATWG `url` parser on loopback/private/link-local/IPv6 ULA/IPv4-mapped hosts (lookalike domains such as `127.0.0.1.evil.example` are rejected); a remote endpoint (`AQUAPILOT_AI_BASE_URL`) gets a Bearer key from `AQUAPILOT_AI_API_KEY` (never returned by APIs). LLMs only select among already-guarded feasible candidates and explain; they never change targets, limits or controller outputs. Failures/timeouts fall back to local rules with `degraded=true`. An enabled remote endpoint is a trust boundary because prompts contain plant state. |
| Data persistence | SQLite in WAL mode with an exclusive process lock per DB path. `AQUAPILOT_SQLITE_SYNCHRONOUS=normal|full|extra` (default `normal`, invalid falls back to `normal`) controls durability; use `full`/`extra` when power-loss audit durability matters more than write latency. `aquapilot-v2 backup` creates a consistent snapshot and verifies `PRAGMA integrity_check` before publishing it atomically; all SQLite connections set a 5 s busy timeout. Audit records form a SHA-256 hash chain; `normal` is not a power-loss guarantee — replicate backups and use UPS/durable storage where audit durability is contractual. |
| Secrets | No secrets in the repository; `.env.example` contains empty placeholders only. Tokens, API keys and gateway passwords are read from the process environment and omitted from status/API responses. |
| AI/MCP surface | The optional `aquapilot-v2 mcp` stdio server forwards only to the configured HTTP API with an optional Bearer token; it exposes no direct filesystem or PLC access. |

## Known limitations

- Opt-in RBAC replaces the retired single-token V1 model. Local accounts are optional single-tenant demo self-registration: there is no email verification, MFA, SSO, password reset flow or per-user experiment isolation (all accounts get `operator` and share data). Deploy public internet demos only with TLS, rate limiting and backups; keep admin/ops tokens private.
- Rate-limit counters and static token tables are in-process; restarting resets rate-limit windows. Account users/sessions persist in SQLite (`users`, `user_sessions`).
- No built-in TLS listener or FIPS-mode claim.
- The 3D console requires browser WebGL2 and executes large inline scripts; CSP allows inline code for the single-file offline design. Console sources live under `web/src/` and are deterministically inlined by `web/build.py`.
- Real PLC/DCS commissioning, same-plant BOD5 laboratory validation and formal standards certification are customer/third-party gates (`PENDING_SITE_DATA`), not software deliverables.
- SQLite uses one process-wide connection guarded by a mutex; sufficient for a single-binary local/low-concurrency deployment, not a multi-tenant database.

## Dependency security

CI runs `cargo audit` against `rust-v2/Cargo.lock` with `cargo-audit 0.22.2`.
`rust-v2/.cargo/audit.toml` contains **accepted, documented upstream exceptions**
only:

- `RUSTSEC-2026-0049`, `-0098`, `-0099`, `-0104`, `-0382` (`rustls-webpki 0.102.8`): `rumqttc 0.25.1` (latest crates.io release, and upstream `main` at the time of writing) directly pins `rustls-webpki 0.102.8`. Reachable only when real MQTT-over-TLS is enabled; the default mock gateway does not use it. Mitigation: use `ca_cert_path` and/or `server_cert_pins` for production MQTT and re-audit as soon as a `rumqttc` release upgrades webpki.

`cargo audit` also reports two informational `unmaintained` warnings
(`chrono` via `async-opcua`, `rustls-pemfile` via `rumqttc`). AquaPilot itself no
longer depends on `rustls-pemfile` directly since v0.2.29 (MQTT PEM parsing moved
to `rustls-pki-types`). They are not vulnerability advisories; track replacements
in minor releases.

Since v0.2.30 the service crates contain no Rust `unsafe` blocks: the instance
lock (`flock`) and Linux atomic no-replace rename (`renameat2`) use the safe
`rustix` API (`FlockOperation`, `renameat_with`), and the direct `libc`
dependency was removed. `rustix` remains in the dependency tree through
`tempfile`/`rustls` ecosystem crates; no new external service was introduced.

If you discover a new advisory, do not add it to the ignore list without a
written reachability assessment and mitigation in this file.
