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
| `render_v2_dashboard.py`, `render_v2_pac_dashboard.py`, `render_v2_tertiary_dashboard.py` | Render the V2 30-day dashboard evidence images |

## Conventions

- All scripts target the Rust V2 service; old TypeScript V1 scripts were removed
  in v0.2.13. They are Python 3 standard-library only unless noted (dashboard
  renderers use matplotlib/numpy).
- Harnesses that start the service take `--bin` (soak_v2/coverage_v2/journeys_v2)
  or run a specified binary (rollback_drill); defaults point at `rust-v2/target`.
- Evidence output is JSON with explicit `completed_24h`, `simulation_only` and
  `field_write` style flags; never edit those by hand.
- Scripts are verification aids; the runtime contract lives in `docs/V2-API.md`
  and the Rust tests.