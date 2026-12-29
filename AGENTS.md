# Working on AquaPilot

Guidance for humans and AI assistants changing this repository. It records the
rules that are not obvious from the code and the traps that already cost time.

## What this project is

AquaPilot is **AI-full-automation wastewater treatment digital twin** built as a
clean-room Rust workspace under `rust-v2/`:

- `aquapilot-domain` — topology, units, shared domain types;
- `aquapilot-model` — ASM1, ASM2d, ADM1, Takács, sludge line, BSM2 units;
- `aquapilot-engine` — topology compiler and ASM1 simulator;
- `aquapilot-service` — Axum API/SSE, SQLite store, worker, AI loop, planning,
  EKF, MPC, calibration, autolab, industrial gateways, field safety, embedded UI;
- `aquapilot-cli` — `aquapilot-v2` binary: `serve`, CLI simulations, MCP,
  gateway checks and consistent SQLite backup.

The old TypeScript V1 app and its legacy monitoring projections were removed in
v0.2.13. Do not reintroduce a second implementation or aliases for deleted V1
routes (`/api/snapshot`, `/api/topology`, `/api/history/snapshots`,
`/api/standards`, `/api/limits`).

## Before you change anything

1. Read the relevant current docs: `docs/V2-API.md`, `docs/V2-UI.md`,
   `docs/V2-AI-AUTOMATION-PLAN.md`, and the latest `docs/V2-v0.2.*.md`.
2. Run the baseline gates from `rust-v2/`:
   `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings
cargo audit                            # accepted upstream exceptions: rust-v2/.cargo/audit.toml + SECURITY.md`,
   `cargo test --workspace`.
3. Find the existing test for the area. If there is none, say so in the change
   description instead of implying coverage that does not exist.

## Rules that matter

- **AI automates the loop; the deterministic kernel computes every number.**
  Humans set goals, boundaries and exception handling. The LLM may choose among
  already-verified candidates and explain; it must never alter targets, limits,
  controller values, guardrails, milestone status, or safety policy.
- **Never claim a number you did not measure.** Benchmarks and release notes must
  match the built binary or a command in the repo. Keep `completed_24h=false`
  unless a real 86400 s wall-clock run finished. Accelerated-equivalent soak is
  not a real 24 h run.
- **Guardrails are hard constraints.** Any new control path must pass the same
  hard bounds, rate limits, interlocks, EKF guard, simulation gate, two-stage
  audit and rollback/emergency-stop path. `simulation` remains the default;
  `field_write=false` unless an explicit field policy succeeds.
- **Empty is not zero.** Missing measurement, disabled persistence and a zero
  value are distinct; do not fabricate values or collapse them in API/UI.
- **Separate software capability from site acceptance.** Production Cutover is
  NO-GO until operator/third-party site gates (same-plant BOD5 lab validation,
  physical PLC/DCS commissioning, formal certification) are supplied. Never
  present synthetic/public data as site acceptance.
- **No obsolete compatibility.** Delete dead aliases, old V1 projections and
  unreferenced old fields when removing them is safe; keep only real upstream
  protocol compatibility (OPC UA/Modbus/MQTT, RFC 9457, OpenAPI 3.1, legacy
  SQLite schema migrations that preserve existing user data).

## Verification contract

```bash
cd rust-v2
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo audit                            # accepted upstream exceptions: rust-v2/.cargo/audit.toml + SECURITY.md
cargo test --locked --workspace         # 299 tests in v0.2.34
cargo build --locked --release -p aquapilot-cli
```

V2 acceptance harnesses (Python, from repo root):

```bash
python3 scripts/coverage_v2.py --summary /tmp/coverage.json
python3 scripts/journeys_v2.py --summary /tmp/journeys.json
python3 scripts/soak_v2.py --duration 60 --summary /tmp/soak-smoke.json
python3 scripts/auth_probe_v2.py --out /tmp/auth-probe.json
python3 scripts/accounts_probe_v2.py --out /tmp/accounts-probe.json
python3 scripts/http_compression_probe_v2.py --out /tmp/http-compression-probe.json
python3 scripts/rollback_drill.py --out /tmp/rollback-drill.json
python3 scripts/cutover_gate_v3.py --api http://127.0.0.1:5320 --out /tmp/gate.json
```

Inline frontend sources live under
`rust-v2/crates/aquapilot-service/web/src/` (`index.template.html`, `app.css`,
`app.js`, `vendor-three.js`, `scene3d.js`); regenerate the embedded
`web/index.html` with `python3 rust-v2/crates/aquapilot-service/web/build.py`
and run CI's `build.py --check`. The generated file has three `<script>` blocks
(app, offline Three.js vendor, 3D scene layer). Validate JS syntax with
`node --check` after editing and keep static DOM IDs unique.

## Release discipline

- Semantic version `vMAJOR.MINOR.PATCH`; bump `rust-v2/Cargo.toml` workspace
  version, `CHANGELOG.md` top section and `CITATION.cff` together.
- One logical change per commit; conventional commit subject; push
  GitHub/Gitee/GitCode `main`.
- Release evidence goes in `docs/V2-vX.Y.Z.md`; screenshots/quality JSON under
  `docs/cutover/` and `docs/screenshots/`.
- Never commit `soak-24h-run-*/`, private keys/tokens, real `.env`, local
  runtime SQLite DBs or build output.

## Traps already hit

| Symptom | Cause / location |
| --- | --- |
| UI shows 100% on a safe hold | progress must count only done+skipped milestones, never running-cycle ratio |
| Field write succeeded without audit | intent audit must be written first; policy/guard/EKF gates must all pass |
| Auto/manual field write still succeeds on a faulted asset | `field.rs` must call `blocking_assets_for_points` for commands and manual confirmation; blocked assets fail closed with `asset_operational_interlock` / 409 `FIELD_ASSET_INTERLOCK`, except a healthy same-point `running` backup covers fault/maintenance; `esd_tripped` always blocks |
| ESD reset turns standby/maintenance assets into running | `trip_esd` / plant ESD must persist `pre_esd_status` + `pre_esd_failover_active`, and reset must restore that exact prior state via `restore_pre_esd_status` before releasing failover backups |
| `NaN` queue gauge treated as empty | unreadable store emits `NaN` and `aquapilot_store_healthy 0` |
| Health says healthy forever after watchdog dies | `watchdog.fresh` must age out after 30 s |
| LLM changes boundary/target | planning/guardrails are deterministic; LLM only selects/explains |
| Old V1 route reappears | removed routes must stay 404; current API is `/api/v1/*` plus `/api/health`, `/api/auth-required`, `/api/metrics`, `/api/openapi.json` |

## Where to look first

- Simulation: `rust-v2/crates/aquapilot-model/src/`, `aquapilot-engine/src/sim.rs`
- API + routing: `aquapilot-service/src/api.rs`
- AI loop + plan: `automation.rs`, `planning.rs`, `estimation.rs`, `mpc.rs`
- Safety/field/gateway: `field.rs`, `field_watchdog.rs`, `industrial.rs`, `gateway.rs`, `opcua.rs`, `assets.rs` (asset state machine, N+1 standby failover, ESD pre-state restore + plant ESD, design-life health wear, runtime/calendar preventive maintenance, work-order start/cancel/priority/assignee/overdue lifecycle, spare-parts inventory/consumption, reliability metrics, field interlock)
- Persistence: `store.rs`
- UI: `aquapilot-service/web/index.html`
- Latest release evidence: `docs/V2-v0.2.34.md`