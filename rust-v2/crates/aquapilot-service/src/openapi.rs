//! OpenAPI 3.1 contract document for the AquaPilot V2 HTTP surface.
//!
//! Kept separate from request handlers so the API router stays readable; the
//! response is immutable per process and cached by the `/api/openapi.json`
//! handler via `OnceLock`.

use serde_json::{json, Value};

use crate::api::AUTH_READ_PATHS;

pub(crate) fn openapi_document() -> Value {
    let mut document = json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AquaPilot V2 experiment API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Persistent, idempotent wastewater treatment experiments. When bearer auth is enabled (AQUAPILOT_TOKENS / AQUAPILOT_API_TOKEN / AQUAPILOT_ACCOUNTS), every data read endpoint normally requires a viewer/operator/admin role; optional local accounts add register/login/session tokens, and AQUAPILOT_GUEST_READ=true lets anonymous visitors read GET endpoints while writes still require an account or token. /, /api/health, /api/auth-required, /api/openapi.json, /api/v1/presets and /api/v1/auth/{register,login} stay public."
        },
        "security": [{"bearerAuth": []}],
        "paths": {
            "/": {"get": {"summary": "Visual process studio", "responses": {"200": {"description": "HTML console"}}}},
            "/api/health": {"get": {"summary": "Service health", "responses": {"200": {"description": "OK"}}}},
            "/api/auth-required": {"get": {"summary": "Whether bearer auth is required, and the resolved role of the presented token or account session", "description": "Public probe. `required` is false and `role` is admin when auth is disabled. When auth is enabled, `role` is viewer/operator/admin for a known Bearer token or account session; if AQUAPILOT_GUEST_READ=true an anonymous/unknown visitor gets role `guest` (GET-only read-only), otherwise null. Also returns accounts_enabled, registration_enabled, guest_read and the signed-in user (id/username/email/role) when a local account session is presented.", "responses": {"200": {"description": "Auth requirement, resolved role, feature flags and optional user"}}}},
            "/api/metrics": {"get": {"summary": "Prometheus text metrics (V2)", "responses": {"200": {"description": "text/plain; version=0.0.4 metrics"}}}},
            "/api/openapi.json": {"get": {"summary": "This document", "responses": {"200": {"description": "OpenAPI 3.1 document"}}}},
            "/api/v1/presets": {"get": {"summary": "Embedded scenario presets", "responses": {"200": {"description": "Preset list with model configs"}}}},
            "/api/v1/industrial/points": {"get": {"summary": "Industrial point image (mock or real gateway)", "responses": {"200": {"description": "Point list with adapter, range and quality"}}}},
            "/api/v1/industrial/adapters": {"get": {"summary": "Industrial adapter health; real gateway includes last check", "responses": {"200": {"description": "OPC UA / Modbus / MQTT adapter states"}}}},
            "/api/v1/industrial/write": {
                "post": {
                    "summary": "Write a setpoint through a configured real OPC UA/Modbus mapping or the mock adapter: audit intent first, then the field write, then the audit outcome",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object", "required": ["point_id", "value"],
                        "properties": {"point_id": {"type": "string", "minLength": 1}, "value": {"type": "number"}, "client_id": {"type": "string", "maxLength": 64}, "reason": {"type": "string", "maxLength": 400}}
                    }}}},
                    "responses": {
                        "201": {"description": "Point updated; industrial.write.intent and industrial.write records appended to the hash chain"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Unknown point"},
                        "409": {"description": "Read-only point"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Value outside range or unknown field"},
                        "500": {"description": "Audit failure; code and detail state whether the intent was recorded and whether the physical write was attempted or applied"}
                    }
                }
            },
            "/api/v1/industrial/audit": {"get": {"summary": "Hash-chained write audit", "parameters": [{"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 200}}], "responses": {"200": {"description": "Newest audit records first"}}}},
            "/api/v1/watchdog": {"get": {"summary": "Queue watchdog status", "responses": {"200": {"description": "Last watchdog check, stale threshold and warning"}}}},
            "/api/v1/ai/status": {"get": {"summary": "Configured AI provider status (local model / remote model / local evidence rules)", "responses": {"200": {"description": "Provider kind, model, mode, redacted endpoint, local setup hints and fallback policy"}}}},
            "/api/v1/ai/models": {"get": {"summary": "Probe the configured OpenAI-compatible endpoint /models and list available models without leaking API keys", "responses": {"200": {"description": "configured, local, provider_kind, endpoint, reachable, models, recommended_model, error"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Viewer or higher required"}}}},
            "/api/v1/ai/explain": {
                "post": {
                    "summary": "Explain a completed experiment with the configured AI provider",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object", "required": ["experiment_id"],
                        "properties": {"experiment_id": {"type": "string", "format": "uuid"}, "question": {"type": "string", "maxLength": 500}}
                    }}}},
                    "responses": {
                        "200": {"description": "Answer plus scorecard, alarms and audit"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Experiment not found"},
                        "409": {"description": "Result not ready"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Unknown field or question too long"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/ai/cycles": {
                "post": {
                    "summary": "Start an AI decision cycle: observe, estimate, forecast, plan, verify, execute, audit, review (simulation by default; guarded gateway write when field policy permits)",
                    "description": "v0.2.0 runs on the deterministic ASM2d / ASM2d-parallel digital twin. Each cycle executes only candidates that pass whitelist, hard-range, rate-limit, config-shape, simulation-budget, goal-compliance and EKF guardrails. Only one cycle may run at a time. Field policy defaults to the persisted runtime policy (default simulation, no gateway write); auto_with_guardrails writes whitelisted setpoints through the industrial gateway with interlocks, rate limits, two-phase audit and rollback; simulated gateway is explicitly labeled when no real gateway config is present.",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "maxLength": 128},
                            "model": {"type": "string", "enum": ["asm2d", "asm2d-parallel"], "default": "asm2d"},
                            "config": {"type": "object", "description": "Omit for the bundled A2O + PAC + tertiary default"},
                            "goal": {"type": "object", "properties": {
                                "name": {"type": "string"},
                                "effluent_limits": {"type": "object", "properties": {"cod": {"type": "number", "default": 50}, "ss": {"type": "number", "default": 10}, "nh4_n": {"type": "number", "default": 5}, "tn": {"type": "number", "default": 15}, "tp": {"type": "number", "default": 0.5}}},
                                "aeration_cap": {"type": ["number", "null"], "default": 36000, "description": "Cap on Σ(reactor.volume_m3 * reactor.kla_h); 0.0.41 aeration-load proxy, not a power meter"},
                                "max_balance_residual_pct": {"type": ["number", "null"]}
                            }},
                            "mode": {"type": "string", "enum": ["explain", "advise", "auto"], "default": "auto"},
                            "cycles": {"type": "integer", "minimum": 1, "maximum": 96, "default": 24},
                            "cycle_min": {"type": "number", "minimum": 1, "maximum": 720, "default": 60},
                            "warmup_min": {"type": "number", "minimum": 0, "maximum": 10080, "default": 1440},
                            "dt_min": {"type": "number", "exclusiveMinimum": 0, "maximum": 1, "default": 1},
                            "sample_every_min": {"type": "number", "exclusiveMinimum": 0},
                            "sludge_days": {"type": "number", "default": 30},
                            "sludge_dt_days": {"type": "number", "default": 0.002},
                            "max_iterations": {"type": "integer", "minimum": 0, "maximum": 64, "default": 0},
                            "relaxation": {"type": "number", "minimum": 0, "maximum": 1, "default": 0},
                            "initial_controls": {"type": "object", "description": "Optional overrides for do_setpoint / internal_recirc / ras_ratio / was_ratio / pac_dose"},
                            "disturbance_amplitude": {"type": "number", "minimum": 0, "maximum": 0.3, "default": 0.08},
                            "mpc_enabled": {"type": "boolean", "default": true, "description": "0.0.47: include a 24 h scenario-verified MPC candidate in the AI plan stage"},
                            "scenario": {"type": "string", "enum": ["normal", "storm", "low_temp", "shock_load", "fan_fault"], "default": "normal", "description": "Synthetic closed-loop stress scenario (asm2d only)"},
                            "field_policy": {"type": "string", "enum": ["simulation", "read_only", "dry_run", "auto_with_guardrails", "manual_confirm"], "description": "Optional per-run override; omit to use persisted runtime field policy (default simulation)"},
                            "field_fault": {"type": "string", "enum": ["none", "comm_timeout_once", "comm_timeout_persistent", "interlock_open", "point_quality_bad"], "default": "none", "description": "Synthetic field fault injection for acceptance; requires asm2d and auto_with_guardrails when combined with field_policy override"},
                            "sensor_faults": {
                                "type": "array",
                                "maxItems": 8,
                                "description": "0.0.43 EKF-ASM1-CSTR guard: injected sensor faults. A critical fault or low-confidence estimate blocks automatic execution and holds current controls.",
                                "items": {
                                    "type": "object",
                                    "required": ["sensor", "kind"],
                                    "properties": {
                                        "sensor": {"type": "string", "enum": ["cod", "bod", "ss", "nh4_n", "no3_n", "do"]},
                                        "kind": {"type": "string", "enum": ["stuck", "drift", "bias", "offline", "out_of_range", "duplicate_timestamp"]},
                                        "start_min": {"type": "number", "minimum": 0, "maximum": 720},
                                        "end_min": {"type": "number", "minimum": 0, "maximum": 720},
                                        "magnitude": {"type": "number"}
                                    }
                                }
                            }
                        }
                    }}}},
                    "responses": {
                        "202": {"description": "Cycle accepted; Location points to the decision chain"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role (operator required)"},
                        "409": {"description": "Another AI decision cycle is already running"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                },
                "get": {
                    "summary": "List AI decision cycles",
                    "parameters": [{"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100}}],
                    "responses": {"200": {"description": "Newest decision cycles first"}}
                }
            },
            "/api/v1/ai/cycles/{id}": {
                "get": {
                    "summary": "Decision cycle detail with full step chain for replay",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "Cycle summary and ordered decision steps"}, "404": {"description": "Not found"}}
                }
            },
            "/api/v1/mpc/solve": {
                "post": {
                    "summary": "Solve a 24-72 h constrained multi-objective MPC plan for the ASM2d plant",
                    "description": "0.0.46 linearized-gain MPC: finite-difference plant identification, Clarabel QP with bounds/move limits/soft effluent constraints, full-plant verification of the first move, and safe fallback to current controls. Simulation only; field_write=false.",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "maxLength": 128},
                            "model": {"type": "string", "enum": ["asm2d"], "default": "asm2d"},
                            "config": {"type": "object", "description": "Optional ASM2d plant config; omit for bundled A2O + PAC + tertiary"},
                            "horizon_h": {"type": "number", "minimum": 24, "maximum": 72, "default": 48},
                            "stages": {"type": "integer", "minimum": 2, "maximum": 8, "default": 4},
                            "objective": {"type": "object", "properties": {
                                "effluent_weight": {"type": "number", "default": 1.0},
                                "energy_weight": {"type": "number", "default": 0.15},
                                "chemical_weight": {"type": "number", "default": 0.10},
                                "sludge_weight": {"type": "number", "default": 0.05},
                                "move_weight": {"type": "number", "default": 0.20}
                            }},
                            "effluent_limits": {"type": "object", "properties": {
                                "cod": {"type": "number", "default": 50}, "bod5": {"type": "number", "default": 10},
                                "ss": {"type": "number", "default": 10}, "nh4_n": {"type": "number", "default": 5},
                                "tn": {"type": "number", "default": 15}, "tp": {"type": "number", "default": 0.5}
                            }},
                            "initial_controls": {"type": "object", "description": "Optional partial override of current controls within the MPC safe envelope"}
                        }
                    }}}},
                    "responses": {
                        "200": {"description": "MPC plan, QP metadata, baseline/candidate outcomes and verification status"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"},
                        "500": {"description": "MPC simulation or solver failure"}
                    }
                }
            },
            "/api/v1/mpc/pareto": {
                "post": {
                    "summary": "Solve four objective-weight presets and return a verified Pareto comparison",
                    "description": "Runs the 0.0.46 MPC solver for quality, balanced, energy and chemical presets, evaluates default-weight full-plant objectives and chooses the lowest verified point. Simulation only; field_write=false.",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "maxLength": 128},
                            "model": {"type": "string", "enum": ["asm2d"], "default": "asm2d"},
                            "config": {"type": "object"},
                            "horizon_h": {"type": "number", "minimum": 24, "maximum": 72, "default": 48},
                            "stages": {"type": "integer", "minimum": 2, "maximum": 8, "default": 4},
                            "effluent_limits": {"type": "object"},
                            "initial_controls": {"type": "object"},
                            "scenarios": {"type": "array", "items": {"type": "string", "enum": ["normal", "storm", "low_temp", "shock_load", "fan_fault"]}}
                        }
                    }}}},
                    "responses": {
                        "200": {"description": "Four preset points, recommended preset/controls and selection reason"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"},
                        "500": {"description": "MPC simulation or solver failure"}
                    }
                }
            },
            "/api/v1/automation/field-state": {
                "get": {
                    "summary": "Runtime field safety state: emergency stop, persisted field policy, gateway mode and control mapping",
                    "responses": {
                        "200": {"description": "Field safety state"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"}
                    }
                }
            },
            "/api/v1/automation/field-control": {
                "post": {
                    "summary": "Emergency stop / clear emergency stop / change persisted field execution policy",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "required": ["action"],
                        "properties": {
                            "action": {"type": "string", "enum": ["emergency_stop", "clear_emergency_stop", "set_policy"]},
                            "policy": {"type": "string", "enum": ["simulation", "read_only", "dry_run", "auto_with_guardrails", "manual_confirm"]},
                            "reason": {"type": "string", "maxLength": 200}
                        }
                    }}}},
                    "responses": {
                        "200": {"description": "Updated field safety state with audit_seq"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/automation/field-confirmations": {
                "get": {
                    "summary": "List persisted manual-confirm pending sets (newest first)",
                    "parameters": [
                        {"name": "status", "in": "query", "schema": {"type": "string", "enum": ["pending", "confirmed", "rejected", "failed"]}},
                        {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100}}
                    ],
                    "responses": {
                        "200": {"description": "Field confirmation records with commands and decision result"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "422": {"description": "Invalid query"}
                    }
                }
            },
            "/api/v1/automation/field-confirmations/{id}/confirm": {
                "post": {
                    "summary": "Confirm a pending manual-confirm set after live safety revalidation; writes gateway points with two-phase audit, rollback and emergency-stop latch on failure",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {"note": {"type": "string", "maxLength": 200}}
                    }}}},
                    "responses": {
                        "200": {"description": "Confirmation applied; field.confirm.applied plus industrial.write audits"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "404": {"description": "Unknown confirmation id"},
                        "409": {"description": "Not pending, emergency stop active, invalid commands or live revalidation failed"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"},
                        "502": {"description": "Gateway write failed; applied points rolled back where possible and emergency stop latched"}
                    }
                }
            },
            "/api/v1/automation/field-confirmations/{id}/reject": {
                "post": {
                    "summary": "Reject a pending manual-confirm set without writing gateway points",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {"note": {"type": "string", "maxLength": 200}}
                    }}}},
                    "responses": {
                        "200": {"description": "Confirmation rejected with field.confirm.rejected audit"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "404": {"description": "Unknown confirmation id"},
                        "409": {"description": "Not pending"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/autolab/runs": {
                "post": {
                    "summary": "Run deterministic auto-lab: hypotheses, full-plant variants, Pareto, knowledge entries and strategy regression gate",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "maxLength": 128},
                            "model": {"type": "string", "enum": ["asm2d"], "default": "asm2d"},
                            "config": {"type": "object", "description": "Optional ASM2d plant config; omit for bundled A2O + PAC + tertiary"},
                            "goal": {"type": "object", "description": "AutomationGoal (effluent limits + optional aeration cap)"},
                            "duration_min": {"type": "number", "minimum": 60, "maximum": 1440, "default": 1440}
                        }
                    }}}},
                    "responses": {
                        "201": {"description": "Auto-lab completed; result includes history_context (backfilled history samples re-simulated as computed variants when valid) and Location header"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"},
                        "500": {"description": "Auto-lab simulation or persistence failure"}
                    }
                },
                "get": {
                    "summary": "List auto-lab runs newest first",
                    "parameters": [{"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100}}],
                    "responses": {
                        "200": {"description": "Auto-lab runs"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"}
                    }
                }
            },
            "/api/v1/autolab/runs/{id}": {
                "get": {
                    "summary": "Auto-lab run detail with full experiment evidence",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {
                        "200": {"description": "Auto-lab run"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Auto-lab run not found"}
                    }
                }
            },
            "/api/v1/knowledge/backfill": {
                "post": {
                    "summary": "Backfill historical experiments and AI decision cycles into the knowledge base (idempotent, read-only replay)",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {"limit": {"type": "integer", "minimum": 1, "maximum": 200, "default": 50}}
                    }}}},
                    "responses": {
                        "200": {"description": "Backfill counts, inserted entry ids and audit_seq"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator role required"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"},
                        "500": {"description": "Backfill persistence failure"}
                    }
                }
            },
            "/api/v1/knowledge": {
                "get": {
                    "summary": "List or search evidence-backed knowledge entries",
                    "parameters": [
                        {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100}},
                        {"name": "kind", "in": "query", "schema": {"type": "string", "maxLength": 40}},
                        {"name": "query", "in": "query", "schema": {"type": "string", "maxLength": 120}}
                    ],
                    "responses": {
                        "200": {"description": "Knowledge entries newest first"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"}
                    }
                }
            },
            "/api/v1/knowledge/{id}": {
                "get": {
                    "summary": "Knowledge entry detail with evidence and tags",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {
                        "200": {"description": "Knowledge entry"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Knowledge entry not found"}
                    }
                }
            },
            "/api/v1/strategies": {
                "get": {
                    "summary": "List strategy candidates and regression-gate results",
                    "parameters": [{"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100}}],
                    "responses": {
                        "200": {"description": "Strategy candidates"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"}
                    }
                }
            },
            "/api/v1/strategies/{id}": {
                "get": {
                    "summary": "Strategy candidate detail with benchmark and regression checks",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {
                        "200": {"description": "Strategy candidate"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Strategy candidate not found"}
                    }
                }
            },
            "/api/v1/topologies/validate": {
                "post": {
                    "summary": "Validate and compile an ASM1 PlantTopology without running it",
                    "requestBody": {
                        "required": true,
                        "content": {"application/json": {"schema": {"type": "object"}}}
                    },
                    "responses": {
                        "200": {"description": "Topology compiles"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token when auth is enabled"},
                        "403": {"description": "Insufficient role when auth is enabled"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Topology is structurally or hydraulically invalid"}
                    }
                }
            },
            "/api/v1/experiments": {
                "post": {
                    "summary": "Queue an experiment",
                    "parameters": [
                        {"name": "Idempotency-Key", "in": "header", "required": false, "schema": {"type": "string", "maxLength": 128}}
                    ],
                    "requestBody": {
                        "required": true,
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/ExperimentRequest"}
                            }
                        }
                    },
                    "responses": {
                        "202": {"description": "Queued"},
                        "200": {"description": "Idempotent replay"},
                        "400": {"description": "Malformed JSON or invalid idempotency key"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "409": {"description": "Idempotency key reused with a different body"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Queue full; Retry-After is set"}
                    }
                },
                "get": {
                    "summary": "List experiments",
                    "parameters": [
                        {"name": "status", "in": "query", "required": false, "schema": {"type": "string", "enum": ["queued", "running", "succeeded", "failed", "cancelled"]}},
                        {"name": "limit", "in": "query", "required": false, "schema": {"type": "integer", "minimum": 1, "maximum": 100}},
                        {"name": "cursor", "in": "query", "required": false, "description": "Opaque keyset token from the previous page's next_cursor", "schema": {"type": "string"}}
                    ],
                    "responses": {"200": {"description": "Experiment page"}}
                }
            },
            "/api/v1/experiments/{id}": {
                "get": {
                    "summary": "Experiment detail",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "Experiment"}, "404": {"description": "Not found"}}
                }
            },
            "/api/v1/experiments/{id}/cancel": {
                "post": {
                    "summary": "Cancel or request cancellation",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {
                        "202": {"description": "Cancelled or cancellation requested"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Not found"},
                        "409": {"description": "Already terminal"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/experiments/{id}/events": {
                "get": {
                    "summary": "Server-sent status events",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "text/event-stream of experiment status"}}
                }
            },
            "/api/v1/experiments/{id}/samples.csv": {
                "get": {
                    "summary": "Final/sampled time series as CSV",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "CSV"}, "409": {"description": "Experiment not succeeded"}}
                }
            },
            "/api/v1/experiments/{id}/daily.csv": {
                "get": {
                    "summary": "Daily averages as CSV",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "CSV"}, "409": {"description": "Experiment not succeeded"}}
                }
            },
            "/api/v1/experiments/{id}/weekly.csv": {
                "get": {
                    "summary": "Weekly averages as CSV",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "CSV"}, "409": {"description": "Experiment not succeeded"}}
                }
            },
            "/api/v1/experiments/{id}/report.md": {
                "get": {
                    "summary": "Markdown report",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "Markdown report"}, "409": {"description": "Experiment not succeeded"}}
                }
            },
            "/api/v1/studies": {
                "post": {
                    "summary": "Queue a reproducible batch study",
                    "parameters": [{"name": "Idempotency-Key", "in": "header", "required": false, "schema": {"type": "string", "maxLength": 128}}],
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/StudyRequest"}}}},
                    "responses": {
                        "202": {"description": "Study and children queued; Location points to the study"},
                        "200": {"description": "Idempotent replay"},
                        "400": {"description": "Malformed JSON or invalid idempotency key"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "409": {"description": "Idempotency key reused with a different body"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Not enough queue capacity for the whole study"}
                    }
                },
                "get": {
                    "summary": "List studies",
                    "parameters": [
                        {"name": "status", "in": "query", "required": false, "schema": {"type": "string", "enum": ["queued", "running", "succeeded", "partial", "failed", "cancelled", "empty"]}},
                        {"name": "limit", "in": "query", "required": false, "schema": {"type": "integer", "minimum": 1, "maximum": 100}},
                        {"name": "cursor", "in": "query", "required": false, "description": "Opaque keyset token from the previous page's next_cursor", "schema": {"type": "string"}}
                    ],
                    "responses": {"200": {"description": "Study summaries with next_cursor"}, "400": {"description": "Invalid status, limit or cursor"}}
                }
            },
            "/api/v1/studies/{id}": {
                "get": {
                    "summary": "Study detail with variant aggregates and Pareto frontier",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "Study detail"}, "404": {"description": "Not found"}}
                }
            },
            "/api/v1/studies/{id}/cancel": {
                "post": {
                    "summary": "Cancel queued children and request cancellation for running children",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {
                        "200": {"description": "Cancellation counts and current study detail"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Not found"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/studies/{id}/report.md": {
                "get": {
                    "summary": "Study Markdown report",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "Markdown report"}, "404": {"description": "Not found"}}
                }
            },
            "/api/v1/benchmarks": {
                "get": {
                    "summary": "Locked BSM1/BSM2 benchmark reports with explicit scope and gaps",
                    "responses": {"200": {"description": "Benchmark reports (BSM1 official partial, withdrawn legacy candidate, BSM2 waterline partial)"}}
                }
            },
            "/api/v1/standards/industrial": {
                "get": {
                    "summary": "Machine-readable industrial-standards alignment registry (evidence and gaps, not a certification)",
                    "responses": {"200": {"description": "Standards registry with status summary and imported reference-oracle notices"}}
                }
            },
            "/api/v1/datasets": {
                "post": {
                    "summary": "Import a real-data CSV: schema validation, unit normalization and QC report",
                    "responses": {
                        "201": {"description": "Dataset imported with QC report"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "CSV schema validation failed"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                },
                "get": {
                    "summary": "List imported datasets",
                    "parameters": [{"name": "limit", "in": "query", "required": false, "schema": {"type": "integer", "minimum": 1, "maximum": 100}}],
                    "responses": {"200": {"description": "Dataset summaries"}}
                }
            },
            "/api/v1/datasets/sample": {
                "get": {
                    "summary": "Built-in synthetic dirty CSV sample (not a real plant)",
                    "responses": {"200": {"description": "Sample CSV payload with explicit synthetic note"}}
                }
            },
            "/api/v1/datasets/public": {
                "get": {
                    "summary": "Built-in real public WWTP dataset (UCI Water Treatment Plant, CC BY 4.0, 30-day complete slice)",
                    "responses": {"200": {"description": "Public real data CSV payload with attribution, DOI, license and caveats"}}
                }
            },
            "/api/v1/datasets/{id}": {
                "get": {
                    "summary": "Dataset schema, QC report and normalized CSV preview",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {"200": {"description": "Dataset detail"}, "404": {"description": "Not found"}}
                }
            },
            "/api/v1/ml/device": {
                "get": {
                    "summary": "Probe ML training device: CPU cores, detected GPU hardware, compiled accelerator support (CUDA/Metal), auto backend selection and CPU fallback reason",
                    "responses": {"200": {"description": "ML device capability report"}}
                }
            },
            "/api/v1/ml/datasets": {
                "post": {
                    "summary": "Create an ML dataset from a synthetic plant generator, UCI public case, imported dataset, completed experiment samples.csv or uploaded numeric CSV",
                    "responses": {
                        "201": {"description": "Dataset created with sha256, column statistics and preview"},
                        "400": {"description": "Malformed JSON"}, "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Operator required"}, "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"}, "422": {"description": "Invalid source/CSV/columns"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                },
                "get": {"summary": "List ML datasets", "responses": {"200": {"description": "ML dataset summaries"}}}
            },
            "/api/v1/ml/datasets/{id}": {
                "get": {"summary": "ML dataset detail (columns, summary stats, preview)", "responses": {"200": {"description": "Dataset detail"}, "404": {"description": "ML_DATASET_NOT_FOUND"}}}
            },
            "/api/v1/ml/datasets/{id}/csv": {
                "get": {"summary": "Download ML dataset normalized CSV", "responses": {"200": {"description": "CSV"}, "404": {"description": "ML_DATASET_NOT_FOUND"}}}
            },
            "/api/v1/ml/datasets/{id}/split": {
                "post": {"summary": "Preview complete-case train/validation/test split counts for a target + features", "responses": {"200": {"description": "Split preview"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Viewer or higher required"}, "404": {"description": "ML_DATASET_NOT_FOUND"}, "422": {"description": "Invalid split/target"}}}
            },
            "/api/v1/ml/runs": {
                "post": {
                    "summary": "Queue a real ML training run (ridge, MLP neural network via candle with auto GPU/CUDA/Metal selection and explicit CPU fallback, random forest via smartcore) with train/validation/test evaluation",
                    "responses": {
                        "202": {"description": "Run queued; poll status_url"}, "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"},
                        "413": {"description": "Request body exceeds 64 KiB"}, "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"}, "429": {"description": "Rate limit exceeded"}
                    }
                },
                "get": {"summary": "List ML runs (experiment tracking + registry view)", "responses": {"200": {"description": "Run summaries"}}}
            },
            "/api/v1/ml/runs/{id}": {
                "get": {"summary": "ML run detail: metrics, loss curve, predictions, permutation importance, stage", "responses": {"200": {"description": "Run detail"}, "404": {"description": "ML_RUN_NOT_FOUND"}}}
            },
            "/api/v1/ml/runs/{id}/report.md": {
                "get": {"summary": "Download ML training report as Markdown", "responses": {"200": {"description": "Markdown report"}, "404": {"description": "ML_RUN_NOT_FOUND"}}}
            },
            "/api/v1/ml/runs/{id}/predict": {
                "post": {"summary": "Predict with a succeeded run artifact (ridge/MLP/random forest)", "responses": {"200": {"description": "Predictions"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Viewer or higher required"}, "404": {"description": "ML_RUN_NOT_FOUND"}, "409": {"description": "ML_RUN_NOT_READY"}, "422": {"description": "Missing/non-finite features"}}}
            },
            "/api/v1/ml/runs/{id}/promote": {
                "post": {"summary": "Promote a succeeded run to champion of its model_name (previous champion archived)", "responses": {"200": {"description": "Promoted run"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "ML_RUN_NOT_FOUND"}, "422": {"description": "Run not succeeded"}}}
            },
            "/api/v1/workflows": {
                "post": {"summary": "Create a visual workflow DAG definition (nodes/edges + params) with server-side validation", "responses": {"201": {"description": "Workflow created"}, "400": {"description": "Malformed JSON"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "413": {"description": "Request body exceeds 64 KiB"}, "415": {"description": "Content-Type must be application/json"}, "422": {"description": "DAG validation failed"}, "429": {"description": "Rate limit exceeded"}}},
                "get": {"summary": "List workflows", "responses": {"200": {"description": "Workflow summaries"}}}
            },
            "/api/v1/workflows/templates": {
                "get": {"summary": "Built-in workflow templates and node palette", "responses": {"200": {"description": "Templates + node labels"}}}
            },
            "/api/v1/workflows/{id}": {
                "get": {"summary": "Workflow definition detail", "responses": {"200": {"description": "Workflow"}, "404": {"description": "WORKFLOW_NOT_FOUND"}}},
                "put": {"summary": "Update workflow name/description/definition (increments version)", "responses": {"200": {"description": "Updated workflow"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "WORKFLOW_NOT_FOUND"}, "422": {"description": "DAG validation failed"}}},
                "delete": {"summary": "Delete workflow definition (run history is retained)", "responses": {"200": {"description": "Deleted"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "WORKFLOW_NOT_FOUND"}}}
            },
            "/api/v1/workflows/{id}/run": {
                "post": {"summary": "Queue a workflow run; executes nodes in topological order (load → split → train → evaluate → gate → register → audit)", "responses": {"202": {"description": "Workflow run queued"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "WORKFLOW_NOT_FOUND"}, "422": {"description": "Invalid run params"}}}
            },
            "/api/v1/workflow-runs": {
                "get": {"summary": "List workflow runs with per-node results", "responses": {"200": {"description": "Workflow run summaries"}}}
            },
            "/api/v1/workflow-runs/{id}": {
                "get": {"summary": "Workflow run detail with node statuses, outputs and errors", "responses": {"200": {"description": "Workflow run"}, "404": {"description": "WORKFLOW_RUN_NOT_FOUND"}}}
            },
            "/api/v1/calibrations": {
                "post": {
                    "summary": "Queue a bounded Levenberg-Marquardt calibration (simulation candidate only, never auto-applied)",
                    "responses": {
                        "202": {"description": "Calibration job queued"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "409": {"description": "Conflict"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed or dataset unusable"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                },
                "get": {
                    "summary": "List calibration jobs",
                    "parameters": [{"name": "limit", "in": "query", "required": false, "schema": {"type": "integer", "minimum": 1, "maximum": 100}}],
                    "responses": {"200": {"description": "Calibration job summaries"}}
                }
            },
            "/api/v1/calibrations/auto": {
                "post": {
                    "summary": "Drift-triggered calibration: queue only when baseline deviation exceeds threshold; still never auto-applied",
                    "responses": {
                        "200": {"description": "Drift within threshold; no job queued"},
                        "202": {"description": "Drift exceeded threshold; calibration job queued"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed or dataset unusable"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/calibrations/{id}": {
                "get": {
                    "summary": "Calibration job detail with parameters, residuals, FIM, posterior and correlation",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {"200": {"description": "Calibration job detail"}, "404": {"description": "Not found"}}
                }
            },
            "/api/v1/calibrations/{id}/cancel": {
                "post": {
                    "summary": "Cancel a queued calibration or request cancellation of a running one",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {
                        "202": {"description": "Cancellation requested"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role"},
                        "404": {"description": "Not found"},
                        "409": {"description": "Already terminal"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                }
            },
            "/api/v1/estimation/runs": {
                "post": {
                    "summary": "Run the 0.0.43 EKF-ASM1-CSTR state estimation benchmark with optional injected sensor faults (simulation only, synchronous)",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {
                        "type": "object",
                        "properties": {
                            "name": {"type": "string", "maxLength": 128},
                            "scenario": {"type": "string", "enum": ["clean", "do_stuck", "nh4_drift", "cod_offline", "ss_out_of_range", "cod_bias", "compound"], "default": "clean"},
                            "faults": {
                                "type": "array",
                                "maxItems": 8,
                                "items": {
                                    "type": "object",
                                    "required": ["sensor", "kind"],
                                    "properties": {
                                        "sensor": {"type": "string", "enum": ["cod", "bod", "ss", "nh4_n", "no3_n", "do"]},
                                        "kind": {"type": "string", "enum": ["stuck", "drift", "bias", "offline", "out_of_range", "duplicate_timestamp"]},
                                        "start_min": {"type": "number", "minimum": 0},
                                        "end_min": {"type": "number", "minimum": 0},
                                        "magnitude": {"type": "number"}
                                    }
                                }
                            },
                            "duration_min": {"type": "number", "minimum": 300, "maximum": 4320, "default": 1440},
                            "sample_every_min": {"type": "number", "minimum": 5, "maximum": 120, "default": 15},
                            "seed": {"type": "integer", "minimum": 0}
                        }
                    }}}},
                    "responses": {
                        "201": {"description": "State estimation run stored with soft sensors, faults and safe strategy"},
                        "400": {"description": "Malformed JSON"},
                        "401": {"description": "Missing or invalid bearer token"},
                        "403": {"description": "Insufficient role (operator required)"},
                        "413": {"description": "Request body exceeds 64 KiB"},
                        "415": {"description": "Content-Type must be application/json"},
                        "422": {"description": "Validation failed"},
                        "429": {"description": "Rate limit exceeded"}
                    }
                },
                "get": {
                    "summary": "List state estimation runs",
                    "parameters": [{"name": "limit", "in": "query", "required": false, "schema": {"type": "integer", "minimum": 1, "maximum": 100}}],
                    "responses": {"200": {"description": "Newest state estimation summaries first"}}
                }
            },
            "/api/v1/estimation/runs/{id}": {
                "get": {
                    "summary": "State estimation detail: soft sensors with 95% intervals, sensor health, detected faults, validation and safe strategy",
                    "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                    "responses": {"200": {"description": "Full estimation run"}, "404": {"description": "Not found"}}
                }
            }
        },
        "components": {
            "securitySchemes": {
                "bearerAuth": {"type": "http", "scheme": "bearer", "description": "Required on every data endpoint when AQUAPILOT_TOKENS or AQUAPILOT_API_TOKEN is set; roles: viewer (all reads), operator (run/cancel/write), admin (audit)."}
            },
            "schemas": {
                "StudyRequest": {
                    "type": "object",
                    "required": ["name", "base"],
                    "properties": {
                        "name": {"type": "string", "minLength": 1, "maxLength": 128},
                        "base": {
                            "type": "object",
                            "required": ["model"],
                            "properties": {
                                "model": {"type": "string", "enum": ["asm1", "asm2d", "asm2d-parallel", "asm2d-adm1-loop", "adm1", "sludge-line"]},
                                "config": {"type": "object", "description": "Omit to use the bundled default for asm1/asm2d/asm2d-parallel/adm1/sludge-line"},
                                "duration_min": {"type": "number", "minimum": 1, "maximum": 525600, "default": 1440},
                                "dt_min": {"type": "number", "exclusiveMinimum": 0, "maximum": 1, "default": 1},
                                "sample_every_min": {"type": "number", "exclusiveMinimum": 0, "default": 60},
                                "sludge_days": {"type": "number", "exclusiveMinimum": 0, "maximum": 3650, "default": 30},
                                "sludge_dt_days": {"type": "number", "exclusiveMinimum": 0, "default": 0.002},
                                "max_iterations": {"type": "integer", "minimum": 0, "maximum": 64, "default": 0},
                                "relaxation": {"type": "number", "minimum": 0, "maximum": 1, "default": 0}
                            }
                        },
                        "variants": {
                            "type": "array", "maxItems": 12,
                            "items": {
                                "type": "object", "required": ["name"],
                                "properties": {
                                    "name": {"type": "string", "maxLength": 64},
                                    "config": {"type": "object"},
                                    "config_patch": {"type": "object", "description": "RFC 7396 merge patch applied to base.config"},
                                    "controls": {
                                        "type": "object",
                                        "properties": {
                                            "do_setpoint": {"type": "number", "minimum": 0, "maximum": 10},
                                            "internal_recirc": {"type": "number", "minimum": 0, "maximum": 5},
                                            "ras_ratio": {"type": "number", "minimum": 0, "maximum": 5},
                                            "was_ratio": {"type": "number", "minimum": 0, "maximum": 0.5},
                                            "pac_dose": {"type": "number", "minimum": 0, "maximum": 200}
                                        }
                                    }
                                }
                            }
                        },
                        "replicates": {"type": "integer", "minimum": 1, "maximum": 3, "default": 1},
                        "objectives": {
                            "type": "array", "maxItems": 4,
                            "items": {
                                "type": "object", "required": ["metric"],
                                "properties": {
                                    "metric": {"type": "string", "enum": ["score", "passed", "max_balance_residual_pct", "effluent.cod", "effluent.ss", "effluent.nh4_n", "effluent.tn", "effluent.tp"]},
                                    "direction": {"type": "string", "enum": ["min", "max"], "default": "min"}
                                }
                            }
                        }
                    }
                },
                "ExperimentRequest": {
                    "type": "object",
                    "required": ["name", "model", "config"],
                    "properties": {
                        "name": {"type": "string", "minLength": 1, "maxLength": 128},
                        "model": {"type": "string", "enum": ["asm1", "asm2d", "asm2d-parallel", "asm2d-adm1-loop", "adm1", "sludge-line"]},
                        "config": {"type": "object", "description": "Model-specific plant or process configuration"},
                        "duration_min": {"type": "number", "minimum": 1, "maximum": 525600, "default": 1440},
                        "dt_min": {"type": "number", "exclusiveMinimum": 0, "maximum": 1, "default": 1},
                        "sample_every_min": {"type": "number", "exclusiveMinimum": 0, "default": 60},
                        "sludge_days": {"type": "number", "exclusiveMinimum": 0, "maximum": 3650, "default": 30},
                        "sludge_dt_days": {"type": "number", "exclusiveMinimum": 0, "default": 0.002},
                        "max_iterations": {"type": "integer", "minimum": 0, "maximum": 64, "default": 0},
                        "relaxation": {"type": "number", "minimum": 0, "maximum": 1}
                    }
                },
                "Problem": {
                    "type": "object",
                    "required": ["type", "title", "status", "detail", "code"],
                    "properties": {
                        "type": {"type": "string"},
                        "title": {"type": "string"},
                        "status": {"type": "integer"},
                        "detail": {"type": "string"},
                        "instance": {"type": "string"},
                        "code": {"type": "string"},
                        "errors": {"type": "array", "items": {"type": "object"}}
                    }
                }
            }
        }
    });
    // v0.2.12: deterministic task-plan preview. It accepts the same request
    // shape as POST /api/v1/ai/cycles but performs no write and starts no loop.
    let preview_request_body =
        document["paths"]["/api/v1/ai/cycles"]["post"]["requestBody"].clone();
    document["paths"]["/api/v1/ai/plan/preview"] = json!({
        "post": {
            "summary": "Preview a deterministic six-milestone AI task plan (no write, no loop started)",
            "description": "v0.2.12 mission planning: validates the same request as POST /api/v1/ai/cycles, evaluates the deterministic EKF guard preview, and returns milestones, dependencies, safety envelope, replan rules and next actions. Viewer role is sufficient because this endpoint has no side effects; LLM never changes the plan's numbers or guardrails.",
            "requestBody": preview_request_body,
            "responses": {
                "200": {"description": "Deterministic task plan preview (status=planned; status=planned_degraded when the EKF guard preview blocks automatic execution)"},
                "400": {"description": "Malformed JSON"},
                "401": {"description": "Missing or invalid bearer token"},
                "403": {"description": "Insufficient role when auth is enabled"},
                "413": {"description": "Request body exceeds 64 KiB"},
                "415": {"description": "Content-Type must be application/json"},
                "422": {"description": "Validation failed"}
            }
        }
    });
    // v0.2.15: asset registry / maintenance work orders / operational interlock.
    document["paths"]["/api/v1/assets"] = json!({
        "get": {
            "summary": "List operational assets, statuses, runtime/maintenance-due flags and summaries",
            "responses": {"200": {"description": "Asset registry with workflow summary"}}
        },
        "post": {
            "summary": "Register a site asset or N+1 standby backup (optionally mapped to a whitelisted field control point)",
            "description": "Providing backup_for registers a same-kind standby backup on the primary asset's point/control loop; when the primary enters fault or maintenance a healthy standby backup is auto-activated and released back to standby when the primary returns running. ESD never auto-fails over.",
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["name", "kind"],
                "properties": {
                    "id": {"type": "string", "maxLength": 64, "description": "Optional id (letters/digits/-/_); generated when omitted"},
                    "name": {"type": "string", "minLength": 1, "maxLength": 80},
                    "kind": {"type": "string", "enum": ["blower", "pump", "mixer", "dosing_pump", "scraper", "sensor", "other"]},
                    "point_id": {"type": "string", "description": "Existing industrial point id; auto-derived from control when omitted"},
                    "control": {"type": "string", "enum": ["do_setpoint", "internal_recirc", "ras_ratio", "was_ratio", "pac_dose"]},
                    "maintenance_due_hours": {"type": "number", "minimum": 1, "maximum": 100000, "default": 500},
                    "design_life_hours": {"type": "number", "minimum": 100, "maximum": 1000000, "default": 40000, "description": "Runtime wear basis: health loses 100/design_life_hours per running hour"},
                    "calendar_due_days": {"type": "number", "minimum": 0, "maximum": 3650, "default": 90, "description": "Calendar preventive-maintenance interval in days; 0 disables the calendar trigger"},
                    "critical": {"type": "boolean", "default": true},
                    "backup_for": {"type": "string", "description": "Primary asset id when registering an N+1 standby backup; kind/point/control must match"}
                }
            }}}},
            "responses": {
                "201": {"description": "Asset registered; Location points to /api/v1/assets/{id}"},
                "400": {"description": "Malformed JSON"}, "401": {"description": "Missing or invalid bearer token"},
                "403": {"description": "Operator required"}, "409": {"description": "ASSET_EXISTS / ASSET_BACKUP_EXISTS / ASSET_MAINTENANCE_OPEN"},
                "413": {"description": "Request body exceeds 64 KiB"}, "415": {"description": "Content-Type must be application/json"},
                "422": {"description": "Validation failed"}, "429": {"description": "Rate limit exceeded"}
            }
        }
    });
    document["paths"]["/api/v1/assets/esd"] = json!({
        "post": {
            "summary": "Plant-wide ESD: trip all non-ESD assets or reset and restore each asset's prior state",
            "description": "trip records each asset's previous status (and backup failover flag) before latching esd_tripped; reset restores running/standby/maintenance/fault precisely, releases failover backups whose primary is running again, and writes per-asset events plus audit rows and a summary audit. Operator only, write rate limited.",
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["action"],
                "properties": {
                    "action": {"type": "string", "enum": ["trip", "reset"]},
                    "reason": {"type": "string", "maxLength": 200}
                }
            }}}},
            "responses": {
                "200": {"description": "Action, affected count, refreshed assets, asset_audit_seqs and summary audit_seq"},
                "400": {"description": "Malformed JSON"}, "401": {"description": "Missing or invalid bearer token"},
                "403": {"description": "Operator required"}, "413": {"description": "Request body exceeds 64 KiB"},
                "415": {"description": "Content-Type must be application/json"}, "422": {"description": "Validation failed"},
                "429": {"description": "Rate limit exceeded"}
            }
        }
    });
    document["paths"]["/api/v1/assets/{id}"] = json!({
        "get": {
            "summary": "Asset detail with open/history work orders and event timeline",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "responses": {"200": {"description": "Asset detail"}, "404": {"description": "ASSET_NOT_FOUND"}}
        }
    });
    document["paths"]["/api/v1/assets/{id}/transition"] = json!({
        "post": {
            "summary": "Operate the asset state machine (fault / maintenance / ESD / standby / reset) with audit",
            "description": "Fault and ESD are explicit latches. Fault/maintenance/esd_tripped block guardrail and manual-confirm writes to the asset's mapped field point. trip_esd remembers the pre-ESD status and backup failover flag; reset_esd restores that prior state instead of forcing running. Every transition writes an asset event and a hash-chained audit entry.",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["action"],
                "properties": {
                    "action": {"type": "string", "enum": ["report_fault", "reset_fault", "start_maintenance", "complete_maintenance", "trip_esd", "reset_esd", "set_standby", "start_running"]},
                    "reason": {"type": "string", "maxLength": 200},
                    "fault_code": {"type": "string", "enum": ["BEARING_OVERHEAT", "SEAL_LEAK", "MOTOR_OVERLOAD", "VIBRATION_HIGH", "CONTROL_FAULT", "OPERATOR_REPORTED"]},
                    "title": {"type": "string", "maxLength": 120, "description": "Optional work-order title when start_maintenance creates an order"},
                    "notes": {"type": "string", "maxLength": 500}
                }
            }}}},
            "responses": {
                "200": {"description": "Updated asset, event, optional created order and audit sequence"},
                "400": {"description": "Malformed JSON"}, "401": {"description": "Missing or invalid bearer token"},
                "403": {"description": "Operator required"}, "404": {"description": "ASSET_NOT_FOUND"},
                "409": {"description": "ASSET_INVALID_TRANSITION / ASSET_MAINTENANCE_OPEN"},
                "422": {"description": "Validation failed"}, "429": {"description": "Rate limit exceeded"}
            }
        }
    });
    document["paths"]["/api/v1/assets/{id}/runtime"] = json!({
        "post": {
            "summary": "Add simulated/operational runtime hours, apply design-life health wear, and auto-create a preventive-maintenance order when runtime or calendar is due",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["hours"],
                "properties": {"hours": {"type": "number", "exclusiveMinimum": 0, "maximum": 100000}, "reason": {"type": "string", "maxLength": 200}}
            }}}},
            "responses": {"200": {"description": "Updated asset and optional created order"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "ASSET_NOT_FOUND"}, "422": {"description": "Validation failed"}}
        }
    });
    document["paths"]["/api/v1/assets/{id}/orders"] = json!({
        "post": {
            "summary": "Create a manual maintenance work order for an asset (does not change running status)",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["title"],
                "properties": {
                    "title": {"type": "string", "minLength": 1, "maxLength": 120},
                    "notes": {"type": "string", "maxLength": 500},
                    "priority": {"type": "string", "enum": ["low", "normal", "high", "urgent"], "default": "normal"},
                    "assignee": {"type": "string", "maxLength": 60, "default": ""},
                    "planned_hours": {"type": "number", "minimum": 1, "maximum": 8760, "default": 24}
                }
            }}}},
            "responses": {"201": {"description": "Order created; Location points to /api/v1/maintenance/orders/{id}"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "ASSET_NOT_FOUND"}, "422": {"description": "Validation failed"}}
        }
    });
    document["paths"]["/api/v1/maintenance/orders"] = json!({
        "get": {
            "summary": "List maintenance work orders (newest first)",
            "parameters": [
                {"name": "asset_id", "in": "query", "schema": {"type": "string"}},
                {"name": "status", "in": "query", "schema": {"type": "string", "enum": ["all", "open", "in_progress", "completed", "cancelled"]}},
                {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100, "default": 50}}
            ],
            "responses": {"200": {"description": "Work orders with asset names, status, priority, assignee, due/overdue and cancel_allowed"}, "400": {"description": "INVALID_LIMIT / INVALID_QUERY"}}
        }
    });
    document["paths"]["/api/v1/maintenance/orders/{id}/start"] = json!({
        "post": {
            "summary": "Start an open work order (open -> in_progress), moving its asset into maintenance and activating a healthy standby backup when needed",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": false, "content": {"application/json": {"schema": {
                "type": "object", "properties": {"assignee": {"type": "string", "maxLength": 60}}
            }}}},
            "responses": {
                "200": {"description": "Started order, updated asset, event, failover activated backups and audit sequence"},
                "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"},
                "404": {"description": "MAINTENANCE_ORDER_NOT_FOUND"}, "409": {"description": "MAINTENANCE_ORDER_NOT_OPEN / ASSET_INVALID_TRANSITION (ESD tripped)"},
                "422": {"description": "Validation failed"}
            }
        }
    });
    document["paths"]["/api/v1/maintenance/orders/{id}/cancel"] = json!({
        "post": {
            "summary": "Cancel an open work order before work starts (blocked while its asset is in maintenance)",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "properties": {"reason": {"type": "string", "maxLength": 200}}
            }}}},
            "responses": {
                "200": {"description": "Cancelled order, asset, event and audit sequence"},
                "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"},
                "404": {"description": "MAINTENANCE_ORDER_NOT_FOUND"},
                "409": {"description": "MAINTENANCE_ORDER_NOT_OPEN / ORDER_KEEPING_ASSET_IN_MAINTENANCE"},
                "422": {"description": "Validation failed"}
            }
        }
    });
    document["paths"]["/api/v1/maintenance/orders/{id}/complete"] = json!({
        "post": {
            "summary": "Complete an open maintenance order with optional atomic spare-part consumption; releasing the last open order restores the asset to running",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object",
                "properties": {
                    "note": {"type": "string", "maxLength": 500},
                    "parts": {"type": "array", "maxItems": 20, "items": {"type": "object", "required": ["part_id", "quantity"], "properties": {
                        "part_id": {"type": "string", "maxLength": 64}, "quantity": {"type": "number", "exclusiveMinimum": 0, "maximum": 1000000}
                    }}}
                }
            }}}},
            "responses": {"200": {"description": "Completed order, updated asset, released_asset flag, parts_consumed, spare_audit_seqs and audit sequence"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "MAINTENANCE_ORDER_NOT_FOUND / SPARE_PART_NOT_FOUND"}, "409": {"description": "MAINTENANCE_ORDER_TERMINAL / SPARE_PART_INSUFFICIENT (whole batch rolls back, order stays open)"}, "422": {"description": "Validation failed / SPARE_PART_ASSET_MISMATCH"}}
        }
    });
    document["paths"]["/api/v1/spare-parts"] = json!({
        "get": {
            "summary": "List spare parts inventory with low-stock summary",
            "responses": {"200": {"description": "Spare parts and summary (total / low_stock / on_hand_total)"}}
        },
        "post": {
            "summary": "Register a spare part with initial stock and optional dedicated asset",
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["name"],
                "properties": {
                    "id": {"type": "string", "maxLength": 64},
                    "name": {"type": "string", "minLength": 1, "maxLength": 80},
                    "sku": {"type": "string", "maxLength": 64},
                    "unit": {"type": "string", "maxLength": 16, "default": "件"},
                    "on_hand": {"type": "number", "minimum": 0, "maximum": 1000000, "default": 0},
                    "min_quantity": {"type": "number", "minimum": 0, "maximum": 1000000, "default": 0},
                    "location": {"type": "string", "maxLength": 80},
                    "asset_id": {"type": "string", "description": "Optional dedicated asset id; empty means generic"}
                }
            }}}},
            "responses": {"201": {"description": "Spare part registered; Location points to /api/v1/spare-parts/{id}"}, "400": {"description": "Malformed JSON"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "ASSET_NOT_FOUND"}, "409": {"description": "SPARE_PART_EXISTS"}, "422": {"description": "Validation failed"}}
        }
    });
    document["paths"]["/api/v1/spare-parts/{id}"] = json!({
        "get": {
            "summary": "Spare part detail with recent stock movements",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "responses": {"200": {"description": "Spare part and recent movements"}, "404": {"description": "SPARE_PART_NOT_FOUND"}}
        }
    });
    document["paths"]["/api/v1/spare-parts/{id}/adjust"] = json!({
        "post": {
            "summary": "Receive, issue or adjust spare-part stock with a movement row and audit",
            "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["delta"],
                "properties": {"delta": {"type": "number", "description": "Positive receive, negative issue; non-zero"}, "reason": {"type": "string", "maxLength": 200}, "order_id": {"type": "string", "description": "Optional open maintenance order reference"}}
            }}}},
            "responses": {"200": {"description": "Updated part, movement, low_stock and audit sequence"}, "401": {"description": "Missing or invalid bearer token"}, "403": {"description": "Operator required"}, "404": {"description": "SPARE_PART_NOT_FOUND / MAINTENANCE_ORDER_NOT_FOUND"}, "409": {"description": "SPARE_PART_INSUFFICIENT / MAINTENANCE_ORDER_TERMINAL"}, "422": {"description": "Validation failed"}}
        }
    });

    document["paths"]["/api/v1/auth/register"] = json!({
        "post": {
            "summary": "Register a local account with username, email and password (email verification is disabled in this release) and receive an opaque session token",
            "security": [],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["username", "email", "password"],
                "properties": {
                    "username": {"type": "string", "minLength": 3, "maxLength": 32, "description": "Chinese/letters/digits and _ - . only, no whitespace"},
                    "email": {"type": "string", "format": "email", "maxLength": 254},
                    "password": {"type": "string", "minLength": 8, "maxLength": 128}
                }
            }}}},
            "responses": {
                "201": {"description": "Account created and auto-logged-in: token, expires_at, user"},
                "400": {"description": "Malformed JSON"},
                "403": {"description": "REGISTRATION_DISABLED when AQUAPILOT_REGISTRATION_ENABLED=false"},
                "409": {"description": "USERNAME_TAKEN or EMAIL_TAKEN"},
                "413": {"description": "Request body exceeds 64 KiB"},
                "415": {"description": "Content-Type must be application/json"},
                "422": {"description": "Validation failed (username/email/password)"},
                "429": {"description": "Rate limit exceeded"}
            }
        }
    });
    document["paths"]["/api/v1/auth/login"] = json!({
        "post": {
            "summary": "Log in with username or email and password; returns an opaque session token valid for 30 days",
            "security": [],
            "requestBody": {"required": true, "content": {"application/json": {"schema": {
                "type": "object", "required": ["identifier", "password"],
                "properties": {
                    "identifier": {"type": "string", "minLength": 1, "maxLength": 254, "description": "Username or email (case-insensitive)"},
                    "password": {"type": "string", "minLength": 1, "maxLength": 128}
                }
            }}}},
            "responses": {
                "200": {"description": "Logged in: token, expires_at, user"},
                "400": {"description": "Malformed JSON"},
                "401": {"description": "INVALID_CREDENTIALS (generic; does not reveal whether the account exists)"},
                "413": {"description": "Request body exceeds 64 KiB"},
                "415": {"description": "Content-Type must be application/json"},
                "422": {"description": "Validation failed"},
                "429": {"description": "Rate limit exceeded"}
            }
        }
    });
    document["paths"]["/api/v1/auth/me"] = json!({
        "get": {
            "summary": "Current authenticated identity (account user when logged in, or static token subject)",
            "responses": {"200": {"description": "role, subject and user (user is null for static env tokens)"}}
        }
    });
    document["paths"]["/api/v1/auth/logout"] = json!({
        "post": {
            "summary": "Revoke the presented local account session token (static env tokens are not sessions)",
            "responses": {"200": {"description": "ok and revoked flag; safe to call with a stale token"}, "401": {"description": "Missing bearer token"}}
        }
    });

    // The document-level bearerAuth requirement covers every operation except
    // these explicitly public probes/shell/metadata paths.
    for path in [
        "/",
        "/api/health",
        "/api/auth-required",
        "/api/openapi.json",
        "/api/v1/presets",
    ] {
        document["paths"][path]["get"]["security"] = json!([]);
    }
    for path in AUTH_READ_PATHS {
        if let Some(responses) = document["paths"][path]["get"]["responses"].as_object_mut() {
            responses.entry("401".to_owned()).or_insert(
                json!({"description": "Missing or invalid bearer token when auth is enabled"}),
            );
            responses
                .entry("403".to_owned())
                .or_insert(json!({"description": "Insufficient role when auth is enabled"}));
        }
    }
    document
}
