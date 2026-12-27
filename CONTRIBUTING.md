# Contributing

AquaPilot's active implementation is the Rust V2 workspace under `rust-v2/`.
The frozen TypeScript V1 prototype was removed in v0.2.13; do not add a second
runtime or legacy V1 API shims.

## Before you start

```bash
cd rust-v2
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo audit
```

CI runs the same Rust gates plus a line-coverage gate (`cargo llvm-cov
--fail-under-lines 80`), dependency audit, Python protocol probes
(`auth_probe_v2.py`, `local_model_e2e_v2.py`) and service acceptance
(`coverage_v2.py`, `journeys_v2.py`, `soak_v2.py`, rollback drill). Keep all of
them green before opening a PR. Accepted dependency-audit exceptions live in
`rust-v2/.cargo/audit.toml` and must be justified in `SECURITY.md`.

## Branches and commits

- Branch from `main`; the remotes keep a single `main` branch.
- Conventional commits, imperative mood: `fix:`, `feat:`, `docs:`, `refactor:`,
  `test:`, `chore:`.
- Bump `rust-v2/Cargo.toml` (`workspace.package.version`), `CHANGELOG.md` and
  `CITATION.cff` together. Release tags are annotated `vX.Y.Z`; the release
  workflow checks tag/version agreement before publishing the binary.

## Ground rules

- **AI full automation is the product differentiator.** Keep the deterministic
  kernel authoritative for every numeric value; the LLM only selects among
  verified candidates and explains. Never let a model write targets, limits or
  controller outputs directly.
- **Safety paths must stay fail-closed.** New control actions go through
  guardrails, EKF guard, simulation pre-check, field policy, audit and rollback.
- **No fabricated results.** Distinguish measured/test data, model proxies,
  public historical data, and site data. `auto_applied=false`,
  `simulation_only=true` and `completed_24h=false` must remain truthful.
- **No meaningless compatibility.** Delete obsolete projections and aliases
  rather than keeping dead bridges. Keep real protocol/data compatibility only
  (OPC UA/Modbus/MQTT, OpenAPI 3.1/RFC 9457, SQLite schema upgrades that preserve
  existing user data).
- **Tests assert behavior.** Prefer conservation laws, bounds, state machines and
  safety invariants over restating implementation details.
- **Document limits.** State known gaps explicitly in the relevant V2 doc and
  `docs/INDUSTRIAL-STANDARDS.md`; do not call a self-assessment a certification.

## Embedded console

The browser console is shipped as one offline file
`rust-v2/crates/aquapilot-service/web/index.html` embedded in the binary. Edit
the sources under `rust-v2/crates/aquapilot-service/web/src/` (`index.template.html`,
`app.css`, `app.js`, `vendor-three.js`, `scene3d.js`) and run
`python3 rust-v2/crates/aquapilot-service/web/build.py` to regenerate
`index.html`. CI runs `build.py --check` and `node --check` on the sources and
the three inline script blocks.

## Environment

Copy `.env.example` for optional overrides. Never commit a real `.env`, API key,
bearer token or private data. The server reads plain environment variables; the
default bind is loopback and auth is off for local development.

## Reporting issues

Include the command you ran, observed vs expected output, the model/config
fixture used, and whether auth or a real gateway was configured. Security issues
go to `SECURITY.md`, not the public issue tracker.