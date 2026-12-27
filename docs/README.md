# AquaPilot documentation index

## Current contract (start here)

| Document | Purpose |
| --- | --- |
| [`../README.md`](../README.md) / [`../README.zh-CN.md`](../README.zh-CN.md) | Project overview, quick start, verification map |
| [`V2-API.md`](V2-API.md) | Current HTTP/OpenAPI/SSE contract and version notes |
| [`V2-UI.md`](V2-UI.md) | Embedded console layout, interactions and UI acceptance |
| [`V2-AI-AUTOMATION-PLAN.md`](V2-AI-AUTOMATION-PLAN.md) | AI-full-automation positioning, roadmap and status |
| [`V2-v0.2.23.md`](V2-v0.2.23.md) (latest release) | Release evidence and binary hash |
| [`../SECURITY.md`](../SECURITY.md) | Threat model, RBAC, field safety boundary, dependency audit exceptions |
| [`DEPLOYMENT.md`](DEPLOYMENT.md) | Build, run, Docker/systemd, TLS proxy, backup/restore, upgrade |
| [`ACCEPTANCE-RESPONSIBILITY.md`](ACCEPTANCE-RESPONSIBILITY.md) | Developer vs site-owner acceptance responsibilities |
| [`INDUSTRIAL-STANDARDS.md`](INDUSTRIAL-STANDARDS.md) | Standards ledger and honest gaps (not a certification) |
| [`../CHANGELOG.md`](../CHANGELOG.md) | Full release history |
| [`../scripts/README.md`](../scripts/README.md) | Verification scripts and how to run them |

## Screenshots and promotional assets

Only curated images are tracked under `docs/screenshots/` (current-release
acceptance screenshots plus 9 promotional concept images); see
[`screenshots/README.md`](screenshots/README.md). The full historical
screenshot set is archived locally outside Git for promotion/provenance and is
not uploaded wholesale.

## Historical / provenance only

Earlier V1 design notes, audits, roadmaps, per-version soak evidence and
`V2-v0.2.x` release notes are retained for provenance. Documents that mention
Node/TypeScript, `npm`, the old single `AQUAPILOT_TOKEN`, WebSocket or the old
`/api/snapshot` routes describe retired generations and are **not** the current
contract.

- [`archive/`](archive/) — archived V1-era work log and `.aqg` construction notes
- `V2-v0.2.0.md` … `V2-v0.2.23.md` — release evidence snapshots
- `V2-0.0.*.md` — early V2 milestone notes
- `INDUSTRIAL-READINESS-PLAN.md`, `PROJECT-BASELINE.md`, `ROADMAP-V2.md`, `M2-SERVICES.md`, `API.md`, `AUDIT-REPORT.md` — historical planning/audit records
