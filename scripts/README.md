# Scripts

Development and acceptance helpers for the Rust V2 service. None are needed at
runtime; the single `aquapilot-v2` binary and embedded console are
self-contained.

| Script | What it proves |
| --- | --- |
| `coverage_v2.py` | 11 representative end-to-end service/model cases (5 model kinds, multiple ASM2d scenarios) |
| `journeys_v2.py` | Five role journeys: storm, blower fault, PAC what-if, weekly report, dirty data |
| `soak_v2.py` | Service soak smoke; a 60 s run is not 24 h acceptance |
| `soak_v3.py` | AI-loop wall-clock/accelerated-equivalent soak with fault injection and restarts |
| `topology_journey.py` | ASM1 free-topology validation and run journey |
| `rollback_drill.py` | V2 experiment → SIGTERM stop → SQLite backup → DB removed → restore → restart readback |
| `benchmark_asm2d_30d.py` | 30-day ASM2d full-plant cutover evidence |
| `field_modbus_e2e.py` | Loopback Modbus TCP FC03/FC06 field-write boundary check |
| `deadman_real_e2e.py` | Real background dead-man watchdog timeout → emergency-stop latch |
| `history_replay_e2e.py` | History backfill → autolab computed replay variant |
| `cutover_gate_v3.py` | Machine-evaluated Cutover gate from JSON evidence; production remains NO-GO until site gates pass |
| `auth_probe_v2.py` | RBAC/OpenAPI/legacy-route contract probe against a release binary (Viewer/Operator/Admin, 43 read paths) |
| `accounts_probe_v2.py` | Local account register/login/logout/me probe, guest read-only boundary, OpenAPI security and registration-disabled contract |
| `http_compression_probe_v2.py` | Live release probe: gzip console negotiation/size/roundtrip, ETag 304 revalidation, compressed OpenAPI JSON |
| `ui_accounts_audit_v2.js` | Browser account audit against an accounts-mode service (`AQUAPILOT_ACCOUNTS=1 AQUAPILOT_GUEST_READ=1`): guest banner, register auto-login, run, logout, login, mobile dialog fit |
| `local_model_e2e_v2.py` | Loopback mock OpenAI-compatible server: URL normalization, no-key local model, `/models` auto-discovery, chat payload, explain flow |
| `sqlite_durability_bench.py` | Loopback HTTP write p50/p95 + 8-thread read throughput for `AQUAPILOT_SQLITE_SYNCHRONOUS=normal|full|extra`; evidence generator (host-dependent numbers) |
| `ui_acceptance_v2.js` | Desktop + mobile 8-tab overflow/console/error audit and AI model probe UI (requires `playwright-core` + Chromium; see file header) |
| `_harness.py` | Shared stdlib helpers for new acceptance scripts (free port, HTTP JSON, health wait, service lifecycle) |
| `render_v2_dashboard.py`, `render_v2_pac_dashboard.py`, `render_v2_tertiary_dashboard.py` | Render the V2 30-day dashboard evidence images |

## Conventions

- All scripts target the Rust V2 service; old TypeScript V1 scripts were removed
  in v0.2.13. They are Python 3 standard-library only unless noted (dashboard
  renderers use matplotlib/numpy).
- Harnesses that start the service take `--bin`. `soak_v3.py` and `rollback_drill.py`
  default to the release binary; `soak_v2.py`, `coverage_v2.py` and `journeys_v2.py`
  default to `rust-v2/target/debug/aquapilot-v2` for historical reasons, so CI
  passes `--bin rust-v2/target/release/aquapilot-v2` explicitly.
- Evidence output is JSON with explicit `completed_24h`, `simulation_only` and
  `field_write` style flags; never edit those by hand.
- Browser acceptance screenshots are written to `docs/screenshots/`, but new
  images are ignored by `.gitignore`; only curated current-release/promotional
  screenshots are force-added to the repository (see `docs/screenshots/README.md`).
- Scripts are verification aids; the runtime contract lives in `docs/V2-API.md`
  and the Rust tests.