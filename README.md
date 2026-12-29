# AquaPilot

**AI-full-automation wastewater treatment digital twin and industrial process control platform** — deterministic process models, an auditable AI closed loop, and an interactive 3D operations console in one Rust single binary.

[中文](README.zh-CN.md) · [V2 API](docs/V2-API.md) · [UI](docs/V2-UI.md) · [AI automation plan](docs/V2-AI-AUTOMATION-PLAN.md) · [v0.2.36 release evidence](docs/V2-v0.2.36.md)

> **Current implementation: Rust V2 only.** The frozen TypeScript V1 prototype and its legacy read-only monitoring API were removed in v0.2.13; see [v0.2.36 release evidence](docs/V2-v0.2.36.md). Historical documents under `docs/` remain for provenance only.

## What it does

- **CSP-safe sample charts (v0.2.36).** `parseCsv()` now uses `d3.csvParseRows()` with an explicit header-to-object loop instead of `d3.csvParse(text, row => ...)`, whose d3-dsv object converter used `new Function()` and was blocked by the console's strict CSP (`script-src 'self' 'unsafe-inline'`, no `unsafe-eval`). Completed experiments now render the effluent trend chart without the `采样加载失败` toast; CSP is unchanged. Console 3,537,922 bytes (gzip 1,609,288 edge, ETag `"403ef89aa34e9c709206c0c9b84e217d"`); release binary 32,571,576 bytes; 299 tests; local and public `ui_csv_csp_v2.js` 5/5 PASS. Promo film (89 s, 1080p30) is listed in the release evidence.
- **Real rigid-body physics (cannon-es 0.20.0) & cinematic FX (v0.2.35).** The 3D console now runs a genuine offline physics engine (`vendor-cannon.js` 124,242 B, MIT) in every plant scene: 12 tracers on low → 18 high → 24 ultra float in all 5 reactors + clarifier with gravity, buoyancy, drag, collisions and respawn; double-click a pool to drop a buoy, hit「脉冲扰动」to swirl every body with camera kick, hydraulic surge, splash rings and droplets. High/ultra (or the manual checkbox) add a custom cinematic `ShaderPass` (chroma/contrast/saturation/split-tone/vignette/grain), Fresnel + glints + caustics in the water shader, animated volumetric light beams and glow-ringed PBR tracers; pass order Render → Bloom → SSAO/GTAO → Output → Cinematic → FXAA/SMAA. Physics/FX panel in `#render-dialog` shows live `hero · 刚体 N/目标 · 池 6 · 碰撞 · 涟漪`, with split `AquaPhysics` API (`getState/drop/impulse/reset/simulate`). 299 tests; console 3,537,472 bytes (gzip 1,609,146); release binary 32,567,864 bytes (+0.98%). Physics is the 3D visualization/interaction layer — process numerics stay in the Rust kernel.
- **GPU adaptive rendering ceiling, low → ultra (v0.2.34).** The 3D console now has a full quality ladder: `auto`, `low` (byte-for-byte the v0.2.33 ceiling: pixel ratio 1–1.6, 1024 shadow, 8× anisotropy, 1.0× geometry, no AO/AA), `medium`, `high` and `ultra`, plus a 14-control custom mode. `auto` detects the renderer: software WebGL / mobile / WebGL1 stays on `low`; hardware integrated picks `medium`; discrete GPUs pick `high`; high-end discrete picks `ultra`. High adds 16-sample SSAO + FXAA + 1.5× supersampling + 2048 shadows + 1.5× geometry; ultra adds GTAO + SMAA + 2× supersampling (up to 3.5× DPR, 36 MP cap) + 4096 shadows + 16× anisotropy + 1.8× geometry + 2× particles. The bundled offline Three.js r160 now includes official `SSAOPass`, `GTAOPass`, `SMAAPass`, `ShaderPass` and `FXAAShader` (793,044 B, MIT); AO excludes transparent/additive/sprite geometry so glass, water and light shafts stay clean. A frame-rate guard lowers internal resolution below 24 FPS and recovers above 50 FPS; a right-side `◈ 画质` button opens GPU diagnostics, live resolution/FPS/draw stats and the advanced controls, persisted locally (`aquapilot-render-quality-v1`). 299 tests; console 3,378,684 bytes (gzip 1,561,286); release binary 32,252,344 bytes (+1.02%).
- **Daylight industrial console, knowledge graph & tiered navigation (v0.2.33).** The default theme is now a bright industrial workspace: light steel canvas, white cards, dark-slate text, teal/blue/amber accents, and daylight 3D scenes (bright studio lighting, lighter PBR materials, subtle bloom, no night panorama). An offline `Cytoscape.js 3.33.1` knowledge graph links the live process chain, aeration/PAC controls, effluent KPIs, the eight AI-loop stages and real knowledge/strategy entries with node details, filtering, search, quick-locate, PNG export and auto-layout. AI, industrial and benchmark tabs are split into tiered sub-navigation (10 subviews total), advanced AI run fields fold into a `<details>` block, and a `Ctrl/⌘+K` command palette, copy-summary/ID, compact mode, back-to-top and mobile graph quick-locate round out the workflow. 299 tests; console 3,216,537 bytes (gzip 1,499,139); release binary 31,928,248 bytes (+3.53%).
- **Ecosystem & robustness IV (v0.2.32).** Replaced four more handwritten pieces: sensor-noise simulation now uses `rand` ChaCha12 (`StdRng::seed_from_u64`) + `rand_distr::Normal` instead of a custom LCG/Box-Muller pair; LLM choice JSON is extracted with `serde_json` streaming instead of first-`{`..last-`}` slicing; JSON Content-Type validation uses the `mime` parser; the console parses `samples.csv` with offline `d3-dsv` instead of naive comma/newline splitting. 299 tests; console 2,673,530 bytes (gzip 1,332,655); release binary 30,838,328 bytes (+0.05%).
- **Ecosystem replacements III (v0.2.31).** Four more handwritten utility implementations now use mature crates: study config patches use `json-patch` RFC 7396 merge (removing the local recursive `merge_patch`), Argon2 salts use `SaltString::generate(OsRng)` and 256-bit session tokens use 32 OS-random bytes from `rand_core`, CLI MCP idempotency keys use standard UUIDv4 from `uuid`, and MPC dense-to-CSC conversion delegates to Clarabel's `CscMatrix::from` instead of manual `colptr/rowval/nzval` loops. 298 tests; release binary 30,823,992 bytes (+0.24%).
- **Deep audit & safety hardening (v0.2.30).** A module-by-module review fixed six real boundary defects: CSV import now uses the `csv` crate's native comment/blank-line handling instead of pre-splitting lines (so RFC 4180 quoted fields with embedded newlines survive); MQTT topic matching follows the spec for `a/#` matching parent `a` and `$` system-topic protection; the experiment worker refreshes its running heartbeat from the cancel-check callback every 5 seconds so long single-step models (ADM1, sludge line, coupled loop) are no longer misreported as stalled by the watchdog; manual-confirm rollback restores the live pre-write value captured at confirmation time and rejects duplicate point targets; maintenance orders re-check the 1,000,000 per-part total cap after merging duplicate spare-part lines; backup temp files use UUID names to avoid same-second collisions. The last two `unsafe libc` blocks (instance-lock `flock`, atomic `renameat2`) were replaced with safe `rustix` APIs and the direct `libc` dependency was removed. 298 tests; release binary 30,749,104 bytes (+0.11%).
- **Ecosystem hardening (v0.2.29).** Mature crates now replace handwritten utility code: `nalgebra` for calibration LU/inverse/SymmetricEigen and the 12-state EKF, `time` for UTC/RFC 3339 study timestamps, `url` for URL and local-model endpoint classification (fixes lookalike domains such as `127.0.0.1.evil.example` being treated as local), `email_address` for strict mailbox validation, `governor` for per-subject GCRA rate limiting with stale-key pruning, and `rustls-pki-types` + `hex` for MQTT PEM certificates and pin decoding. 294 tests; release binary 30,715,824 bytes (+0.23%).
- **Gzip + ETag delivery (v0.2.28).** The 2.67 MB single-file console now negotiates `Accept-Encoding: gzip` through `tower-http` (`Content-Encoding: gzip`, `Vary: accept-encoding`, 2,670,127 → 1,330,606 bytes, -50.2%; the rest is inline WebP already compressed) and revalidates with `ETag`/`If-None-Match` (`304`, empty body, `Cache-Control: public, max-age=0, must-revalidate`). JSON APIs compress too (`/api/openapi.json` 62,256 → 10,835 bytes) while SSE (`text/event-stream`) stays identity-encoded for incremental streaming. No env var or UI change; the release binary is 30,645,680 bytes.
- **Local accounts + guest read-only (v0.2.27).** Set `AQUAPILOT_ACCOUNTS=1` to enable username + email + password registration (no email verification code), login/logout and `/api/v1/auth/me`; passwords use Argon2id and 30-day `aqs_...` sessions store only SHA-256. Set `AQUAPILOT_GUEST_READ=1` so anonymous visitors can browse every GET read as read-only `guest` while writes and AI compute endpoints stay locked until login. New accounts get `operator` role; static `AQUAPILOT_TOKENS` still work for admin/ops, and the default (env unset) stays token-only as before.
- **AI operates the whole loop; humans set goals, boundaries and exceptions.** Every cycle runs observe → estimate → forecast → plan → verify → execute → audit → review. The six-milestone task plan (`aquapilot.task-plan/1`) is deterministic, can be previewed without side effects, and records replanning/safety events when the EKF guard, guardrails, or candidate feasibility change the plan.
- **Deterministic kernel underneath.** ASM1, ASM2d, ADM1, Takács clarifiers, sludge line, BSM1/BSM2 steady-state benchmarks, EKF state estimation, and Clarabel-backed MPC compute every number. The LLM only selects among already-verified candidates and explains; it never changes targets, limits, or controller outputs.
- **Local model, first-class (v0.2.18, hardened in v0.2.19).** `AQUAPILOT_LOCAL_MODEL_URL` (Ollama / LM Studio / llama.cpp / vLLM / SGLang / Xinference, OpenAI-compatible) needs no API key, auto-discovers from `/models` when the model name is empty, skipping embedding/rerank/speech/image models and preferring chat families (qwen/llama/mistral/deepseek/gemma/phi/chat/instruct), and is probeable from `GET /api/v1/ai/models` and the console. Failures/timeouts fall back to deterministic local rules with `degraded=true`. The Rust backend is CPU-only; the 3D console needs browser WebGL2 (integrated GPU is enough); a local LLM runtime is optional and may use CPU or GPU.
- **Hard safety boundaries.** Field policies (`simulation`, `read_only`, `dry_run`, `auto_with_guardrails`, `manual_confirm`), five-point setpoint mapping, interlocks, per-cycle rate limits, two-stage hash-chained audit, automatic rollback, persistent emergency stop, and an independent dead-man watchdog.
- **Industrial interfaces.** OPC UA (secure channel / subscription / explicit writes), Modbus TCP, MQTT with TLS/mTLS and certificate pinning; mock gateway by default, real gateway only through explicit configuration.
- **Asset & maintenance operations.** Five-state asset state machine (running / standby / fault-latched / maintenance / ESD-latched), whitelisted fault codes with health deductions, maintenance orders; N+1 standby backup auto-failover/release, spare-parts inventory with atomic work-order consumption, availability/MTBF/MTTR; ESD restores the exact pre-ESD state and supports plant-wide ESD, design-life health wear, runtime/calendar dual preventive maintenance, work-order start/cancel/priority/assignee/overdue; ESD always blocks while healthy same-point backups cover fault/maintenance, all audited.
- **3D digital twin & process knowledge graph.** Real WebGL2/PBR scenes built with Three.js r160 (bundled offline with 6 embedded WebP textures: steel/concrete/water albedo + two 1024² normal maps, plus official SSAO/GTAO/SMAA/FXAA post passes), live-bound to process state and rendered in a daylight industrial palette: bright studio lighting, lighter metals/concrete/water, subtle bloom, flow-driven water vertex waves, 824 buoyant bubbles, 220 settling clarifier flocs, pointer-spring camera parallax; clickable into the editor and AI decision chain. A GPU-adaptive quality ladder (v0.2.34) scales pixel ratio, shadows, ambient occlusion, anti-aliasing, geometry detail, particles, anisotropy and reflections from the legacy low ceiling up to ultra. v0.2.35 adds ballistic buoyancy tracers powered by cannon-es plus tiered cinematic post/water/beam effects. An offline Cytoscape.js graph ties together the current process chain, controls, effluent KPIs, AI eight-stage loop, knowledge entries and strategy candidates.
- **One binary + SQLite.** `aquapilot-v2` serves the API, SSE, embedded console, worker, watchdogs, and gateway pollers. Durable experiments, studies, AI cycles, audits and gateway state live in SQLite with consistent backups.

## Quick start

Rust stable toolchain (edition 2021) is required.

```bash
cd rust-v2
cargo run --release -p aquapilot-cli -- serve \
  --bind 127.0.0.1:5173 \
  --db ./aquapilot.sqlite \
  --queue-capacity 32
```

Open <http://127.0.0.1:5173/>. The console and `/api/health`, `/api/auth-required`, `/api/openapi.json`, `/api/v1/presets` are public; enable bearer RBAC with `AQUAPILOT_TOKENS` or `AQUAPILOT_API_TOKEN`, or enable local registration + read-only guest browsing with `AQUAPILOT_ACCOUNTS=1 AQUAPILOT_GUEST_READ=1` (see [`.env.example`](.env.example)).

```bash
# tests and quality gates
cd rust-v2
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# backup
./target/release/aquapilot-v2 backup --db ./aquapilot.sqlite --out ./aquapilot-backup.sqlite
```

For the v0.2.36 release (CSP-safe `d3.csvParseRows` sample parsing fixing the results trend chart, 299 tests, local + public `ui_csv_csp_v2.js` 5/5 PASS, gzip/ETag + public deployment evidence, and the 163 s workflow-first 1080p promo film) plus artifact hashes, see [`docs/V2-v0.2.36.md`](docs/V2-v0.2.36.md). Previous releases: [`docs/V2-v0.2.35.md`](docs/V2-v0.2.35.md), [`docs/V2-v0.2.34.md`](docs/V2-v0.2.34.md), [`docs/V2-v0.2.33.md`](docs/V2-v0.2.33.md), [`docs/V2-v0.2.32.md`](docs/V2-v0.2.32.md), [`docs/V2-v0.2.31.md`](docs/V2-v0.2.31.md).

## Repository layout

| Path | Purpose |
| --- | --- |
| `rust-v2/` | Active Rust workspace: `aquapilot-domain`, `aquapilot-model`, `aquapilot-engine`, `aquapilot-service`, `aquapilot-cli` |
| `rust-v2/crates/aquapilot-service/web/` | Embedded console: edit `src/` then run `python3 web/build.py`; generated single-file `index.html` (app CSS/JS + offline Three.js / Cytoscape.js vendors) |
| `rust-v2/fixtures/` | Official/BSM/User-supplied benchmark fixtures, UCI public data slice, BSM2 reference tables |
| `scripts/*.py` | V2 verification and acceptance harnesses (soak, coverage, journeys, rollback, protocol E2E, dashboards) |
| `docs/` | V2 API/UI/standards/release evidence; older documents are preserved as historical records |
| `.github/workflows/` | Rust fmt/clippy/test/CI and tag release workflow |

## Verification map

| Command | What it proves |
| --- | --- |
| `cargo test --workspace` | 299 unit/integration tests across model, engine, service and worker |
| `python3 scripts/coverage_v2.py` | 11 representative end-to-end service/model cases |
| `python3 scripts/journeys_v2.py` | Five role journeys (storm, blower fault, PAC what-if, weekly report, dirty data) |
| `cargo audit` | Dependency advisory gate (documented upstream exceptions in `rust-v2/.cargo/audit.toml` / `SECURITY.md`) |
| `python3 scripts/auth_probe_v2.py --bin rust-v2/target/release/aquapilot-v2` | Auth/RBAC, 43 read paths, OpenAPI and legacy-route contract probe |
| `python3 scripts/accounts_probe_v2.py --bin rust-v2/target/release/aquapilot-v2` | Account registration/login/logout, guest read-only boundary and registration-disabled contract probe |
| `python3 scripts/http_compression_probe_v2.py --bin rust-v2/target/release/aquapilot-v2` | Live gzip negotiation, ETag 304 revalidation and compressed JSON/OpenAPI probe |
| `BASE=... node scripts/ui_accounts_audit_v2.js` | Browser guest read-only, register auto-login, run experiment, logout/login flow (accounts-mode service) |
| `python3 scripts/local_model_e2e_v2.py --bin rust-v2/target/release/aquapilot-v2` | Local OpenAI-compatible model protocol E2E (mock server) |
| `python3 scripts/soak_v2.py --duration 60` | Service soak smoke (not 24 h acceptance) |
| `python3 scripts/rollback_drill.py` | V2 experiment → stop → SQLite backup → restore → restart recovery drill |
| `python3 scripts/cutover_gate_v3.py --api ...` | Machine-evaluated Cutover gate; production remains **NO-GO** until site gates are supplied |

## Boundaries (read before claiming production readiness)

- The software capability gates are met for the current line (BSM2 steady-state full plant, BOD5 model evidence, 30 d COD/SS/TP, accelerated-equivalent soak, V2 backup/restore drill), **but real 24 h wall-clock soak is still pending v0.3.0**.
- **Production Cutover verdict remains NO-GO** because operator/third-party gates are not developer deliverables: same-plant BOD5 lab validation, physical PLC/DCS commissioning and network assessment, and formal standards certification remain `PENDING_SITE_DATA`.
- This is a simulation and AI decision-support/control platform with hard simulation boundaries; it is not a certified design simulator, a substitute for site acceptance, or a guarantee of regulatory compliance.

MIT licensed. See [`LICENSE`](LICENSE), [`SECURITY.md`](SECURITY.md), [`CONTRIBUTING.md`](CONTRIBUTING.md).
