# Deployment (Rust V2)

The active runtime is the single Rust binary `aquapilot-v2` (API, SSE, embedded
console, worker, watchdogs and gateway pollers). The old TypeScript/V1
deployment instructions were retired in v0.2.13; see
[`README.md`](README.md) for the documentation index.

## 1. Build

Prerequisites: Rust stable (tested with 1.100; `rusqlite 0.44` needs ≥1.89), a C
compiler, and (only for local acceptance) Python 3.12+ and optionally Node +
`playwright-core` for browser checks.

```bash
cd rust-v2
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --release -p aquapilot-cli
# output: rust-v2/target/release/aquapilot-v2 (stripped by profile.release)
```

## 2. Run

```bash
export AQUAPILOT_TOKENS='viewer-token:viewer,operator-token:operator,admin-token:admin'
./rust-v2/target/release/aquapilot-v2 serve \
  --bind 127.0.0.1:5173 \
  --db /data/aquapilot.sqlite \
  --queue-capacity 32
```

- The server reads plain environment variables; it does **not** load `.env`
  itself. Copy [`.env.example`](../.env.example) for the full list with defaults.
- Default bind is loopback and auth is off. **Before exposing beyond localhost**,
  enable `AQUAPILOT_TOKENS` (or `AQUAPILOT_API_TOKEN`), terminate TLS at a reverse
  proxy, and keep the SQLite file/backups on restricted storage.
- HTTP delivery (v0.2.28): responses negotiate gzip (console + JSON APIs;
  SSE stays identity-encoded) via `tower-http`, and the embedded console sends
  `ETag` + `Cache-Control: public, max-age=0, must-revalidate` so repeat visits
  revalidate with `304` and an empty body. No env flag is required. If your
  reverse proxy already compresses upstream, leave it enabled or disable one
  layer — double compression is avoided by the `Content-Encoding` check.
- Real rigid-body physics & cinematic FX (v0.2.35): offline `cannon-es 0.20.0` (`vendor-cannon.js`, MIT) runs 12/15/18/24 buoyancy tracers across 6 pools on low/medium/high/ultra, with double-click pool drops, impulse button, splash ripples/droplets, camera kick and water surge; high/ultra (or manual checkbox) enable a cinematic `ShaderPass`, Fresnel water shader and animated volumetric beams. No env var or API contract change; physics/FX prefs are client-local (`fxOverride` in `aquapilot-render-quality-v1`). Console 3,537,472 B, gzip 1,609,146 B, ETag `"c144968e44f5cd67c3d29610f26aec4c"`; release binary 32,567,864 B; public backup `data/pre-v0.2.35.sqlite` 786,432 B.
- GPU adaptive render quality ladder (v0.2.34): the browser console adds `auto / low / medium / high / ultra / custom` quality (low = v0.2.33 ceiling; ultra = 2× DPR up to 3.5×, 36 MP cap, 4096 shadows, GTAO + SMAA, 16× anisotropy, 1.8× geometry, 2× particles), GPU auto-detection, frame-rate guard, local persistence and a render dialog. Offline Three.js r160 bundle now includes official SSAO/GTAO/SMAA/ShaderPass/FXAA addons (console 3,378,684 B, gzip 1,561,286 B, ETag `"e88ca0e57600fe65fd9d56fe504edf08"`). No env var or API contract change; all settings are client-local.
- Daylight industrial console, knowledge graph & tiered navigation (v0.2.33): default UI is now a bright industrial theme with daylight 3D scenes; the console bundles offline `Cytoscape.js 3.33.1` for the live process/knowledge graph, splits AI / industrial / benchmark tabs into 10 subviews, folds advanced AI fields, and adds a `Ctrl/⌘+K` command palette, copy summary/ID, compact mode, back-to-top and mobile graph quick-locate (console 3,216,537 B, gzip 1,499,139 B, ETag `"0e92cd2755104f026337a6cbb50037c4"`). No env var or API contract change.
- Ecosystem & robustness IV (v0.2.32): sensor noise uses `rand` ChaCha12 + `rand_distr` Normal; LLM choice JSON extraction uses `serde_json` streaming; Content-Type validation uses `mime`; the offline console bundles `d3-dsv 3.0.1` for CSV parsing (console 2,673,530 B, gzip 1,332,655 B). No env var or API contract change.
- Ecosystem replacements III (v0.2.31): study config patches use `json-patch` RFC 7396 merge; Argon2 salts use `SaltString::generate(OsRng)` and session tokens use 32 OS-random bytes via `rand_core`; CLI MCP request IDs use `uuid::Uuid::new_v4()`; MPC dense-to-CSC conversion uses Clarabel `CscMatrix::from`. No env var or API contract change.
- Deep audit hardening (v0.2.30): CSV import uses the `csv` crate's native comment/blank-line handling (RFC 4180 multiline quoted fields preserved), MQTT wildcards match spec parent/`$SYS` rules, the experiment worker refreshes its running heartbeat every 5 s during long single-step models, manual-confirm rollback uses live pre-write values and rejects duplicate point targets, maintenance orders re-check the merged spare-part cap, backup temp files use UUID names, and file locking/atomic rename use safe `rustix` APIs with no direct `libc` dependency. No env var or API contract change.
- Ecosystem hardening (v0.2.29): URL/local-model endpoint classification uses `url`,
  email validation uses `email_address`, per-subject rate limiting uses `governor`
  GCRA with periodic pruning of stale keys, and MQTT PEM files/pin hex use
  `rustls-pki-types`/`hex`. No env var or API contract change; keep
  `AQUAPILOT_RATE_LIMIT_PER_MIN` as before (0 disables).
- Local accounts + guest read-only (v0.2.27): add `AQUAPILOT_ACCOUNTS=1` and
  `AQUAPILOT_GUEST_READ=1` to serve `/api/v1/auth/register`, `/login`, `/me` and
  `/logout`. Registration takes username + email + password (no email code),
  hashes passwords with Argon2id, issues 30-day `aqs_...` sessions and gives
  the account `operator` role. Anonymous visitors browse all GET reads as
  read-only `guest`; writes and AI explain/plan preview/topology validation
  require login. Keep `AQUAPILOT_TOKENS` for admin/automation tokens (they
  still take precedence), and set `AQUAPILOT_REGISTRATION_ENABLED=false` to
  close self-registration. Local accounts are single-tenant demo auth: no email
  verification, MFA or per-user data isolation.
- Health check: `GET /api/health` (public); metrics: `GET /api/metrics` (Viewer
  token when auth is enabled); API contract: `GET /api/openapi.json`.
- Local model example (no API key): `AQUAPILOT_LOCAL_MODEL_URL=http://127.0.0.1:11434`
  (Ollama/LM Studio/llama.cpp/vLLM all follow the OpenAI-compatible `/v1` shape).
- SQLite durability: default `AQUAPILOT_SQLITE_SYNCHRONOUS=normal` (WAL fast). For
  field-write/audit deployments where power-loss durability matters more than
  write latency, set `full` (or `extra`). Measured on loopback HTTP: write p50
  0.40 ms (normal) vs 1.69 ms (full) / 1.23 ms (extra); see
  `docs/sqlite-durability-bench-v0.2.21.json` (host-dependent).
- Preflight diagnostics (offline, read-only):
  `./rust-v2/target/release/aquapilot-v2 doctor --db /data/aquapilot.sqlite`
  checks DB integrity, durability mode, auth/RBAC config, AI provider config and
  gateway JSON; exits non-zero only on blocking failures.
- Real PLC/Modbus/MQTT/OPC UA is opt-in via `AQUAPILOT_GATEWAY_CONFIG`; absent
  that variable the server uses the in-process mock gateway and never touches
  field hardware.

## 3. Docker

```bash
docker build -t aquapilot:v0.2.35 .
docker run --rm -p 127.0.0.1:5173:5173 \
  -v aquapilot-data:/data \
  -e AQUAPILOT_TOKENS='viewer-token:viewer,operator-token:operator,admin-token:admin' \
  aquapilot:v0.2.35
```

The image builds with `cargo build --locked --release`, runs as non-root UID
10001, stores state in `/data`, and health-checks `/api/health`. The image is
not built automatically in this workspace when Docker is unavailable; treat it
as an acceptance item on the target host.

## 4. systemd (example)

```ini
[Unit]
Description=AquaPilot V2
After=network-online.target
Wants=network-online.target

[Service]
User=aquapilot
Group=aquapilot
EnvironmentFile=/etc/aquapilot.env
ExecStart=/usr/local/bin/aquapilot-v2 serve --bind 127.0.0.1:5173 --db /var/lib/aquapilot/aquapilot.sqlite --queue-capacity 32
Restart=on-failure
RestartSec=3
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/aquapilot
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

Put `AQUAPILOT_TOKENS`/`AQUAPILOT_API_TOKEN` in `/etc/aquapilot.env` (mode 0600,
owned by root). The binary handles SIGTERM/SIGINT with a bounded graceful
shutdown and exits 0.

## 5. Reverse proxy TLS

Example Caddy snippet (expose only HTTPS):

```caddyfile
aquapilot.example.com {
    reverse_proxy 127.0.0.1:5173
}
```

Do not expose the plain-HTTP port directly to untrusted networks. SSE endpoints
(`/api/v1/experiments/{id}/events`) must not be buffered by the proxy.

## 6. Backup and restore

```bash
# consistent SQLite snapshot (safe while the service is running)
./rust-v2/target/release/aquapilot-v2 backup --db /var/lib/aquapilot/aquapilot.sqlite \
  --out /backups/aquapilot-$(date +%F).sqlite

# restore: stop service, keep a copy of the old DB, replace, start, verify
systemctl stop aquapilot
cp /var/lib/aquapilot/aquapilot.sqlite /backups/pre-restore.sqlite
cp /backups/aquapilot-YYYY-MM-DD.sqlite /var/lib/aquapilot/aquapilot.sqlite
chown aquapilot:aquapilot /var/lib/aquapilot/aquapilot.sqlite
systemctl start aquapilot
curl -fsS http://127.0.0.1:5173/api/health
```

`scripts/rollback_drill.py` automates the experiment → SIGTERM → backup →
restore → restart readback drill.

## 7. Verification before promotion

```bash
# Rust gates + binary (see CI)
cargo fmt --all -- --check && cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace && cargo audit
cargo build --locked --release -p aquapilot-cli

# service acceptance (release binary)
python3 scripts/auth_probe_v2.py --bin rust-v2/target/release/aquapilot-v2
python3 scripts/accounts_probe_v2.py --bin rust-v2/target/release/aquapilot-v2
python3 scripts/local_model_e2e_v2.py --bin rust-v2/target/release/aquapilot-v2
python3 scripts/coverage_v2.py --bin rust-v2/target/release/aquapilot-v2 --summary /tmp/coverage.json
python3 scripts/journeys_v2.py --bin rust-v2/target/release/aquapilot-v2 --summary /tmp/journeys.json
python3 scripts/rollback_drill.py --v2-bin rust-v2/target/release/aquapilot-v2 --out /tmp/rollback.json
python3 scripts/soak_v3.py --accelerated-equivalent --summary /tmp/soak.json --gate-out /tmp/gate.json

# optional browser acceptance (needs playwright-core + Chromium)
PLAYWRIGHT_CORE=./node_modules/playwright-core BASE=http://127.0.0.1:5173 \
  SCREENSHOT_DIR=/tmp/aquapilot-ui-shots node scripts/ui_acceptance_v2.js
```

## 8. Upgrade / rollback

1. Read `CHANGELOG.md` and the matching `docs/V2-vX.Y.Z.md`.
2. Take a `backup` snapshot; deploy the new binary alongside the old one.
3. Restart; verify `/api/health` version, `/api/openapi.json`, auth probe and a
   small experiment.
4. If unhealthy: stop, restore the previous binary and (only if a migration
   requires it) the pre-upgrade DB snapshot, then restart and verify readback.

## 9. Monitoring and boundaries

- Logs: `RUST_LOG=info` or `aquapilot_service=debug` (structured `tracing`).
- Health: `/api/health` includes queue, store, watchdog and persistence state;
  `/api/metrics` exposes Prometheus text metrics (queue depth, studies, store
  health, build version).
- AI loop/states and field state are observable through `/api/v1/ai/cycles`,
  `/api/v1/automation/field-state`, `/api/v1/watchdog` and the embedded console.
- **Production Cutover remains NO-GO** until the real 24 h wall-clock soak is
  run and site gates (same-plant BOD5 lab validation, physical PLC/DCS
  commissioning, formal certification) are supplied by the responsible parties.
  See [`ACCEPTANCE-RESPONSIBILITY.md`](ACCEPTANCE-RESPONSIBILITY.md) and
  [`INDUSTRIAL-STANDARDS.md`](INDUSTRIAL-STANDARDS.md).
