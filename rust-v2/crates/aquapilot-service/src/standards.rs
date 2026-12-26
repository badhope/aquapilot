//! Machine-readable industrial-standards alignment registry.
//!
//! This module deliberately reports **evidence and gaps** instead of claiming
//! certification. A component is only `aligned` when its implementation and
//! regression tests support the stated scope; `partial` means implemented with
//! known benchmark/coverage gaps; `gap` means not yet implemented/imported.

use serde::Serialize;

use crate::benchmarks::benchmark_reports;

#[derive(Debug, Clone, Serialize)]
pub struct IndustrialStandard {
    pub id: &'static str,
    pub standard: &'static str,
    pub scope: &'static str,
    pub status: &'static str,
    pub evidence: Vec<String>,
    pub gaps: Vec<String>,
    pub next_action: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReferenceOracle {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    pub path: &'static str,
    pub purpose: &'static str,
    pub caveat: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct StandardsSummary {
    pub aligned: usize,
    pub partial: usize,
    pub gap: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct StandardsReport {
    pub version: &'static str,
    pub note: &'static str,
    pub summary: StandardsSummary,
    pub standards: Vec<IndustrialStandard>,
    pub reference_oracles: Vec<ReferenceOracle>,
}

pub fn industrial_standards_report() -> StandardsReport {
    let reports = benchmark_reports();
    let bsm1 = reports
        .iter()
        .find(|report| report.id == "bsm1-official")
        .expect("bsm1-official report");
    let bsm1_gated = bsm1
        .items
        .iter()
        .filter(|item| item.passed.is_some())
        .count();
    let bsm1_failed: Vec<&str> = bsm1
        .items
        .iter()
        .filter(|item| item.passed == Some(false))
        .map(|item| item.metric.as_str())
        .collect();
    let bsm1_passed = bsm1_gated.saturating_sub(bsm1_failed.len());
    let bsm2 = reports
        .iter()
        .find(|report| report.id == "bsm2-full-plant")
        .expect("bsm2-full-plant report");

    let mut standards = vec![
        IndustrialStandard {
            id: "iwa-asm1",
            standard: "IWA ASM1 (Henze et al. 1987/2000, IWA STR No. 9)",
            scope: "13-component activated sludge kinetics; heterotrophic/autotrophic growth, hydrolysis, ammonification, alkalinity",
            status: "aligned",
            evidence: vec![
                format!(
                    "BSM1 official Table 6: {bsm1_passed}/{bsm1_gated} gated rows pass at 20% tolerance; failed: {}",
                    if bsm1_failed.is_empty() { "none".to_owned() } else { bsm1_failed.join(", ") }
                ),
                "0.0.44/0.0.45 corrected 1/Y_A nitrate production, (i_XB + 1/Y_A) ammonium assimilation, analytic CSTR oxygen integration, 0.75 TSS conversion and X_ND settling".to_owned(),
                "Unit tests lock IWA stoichiometry and BSM1 open-loop Table 6 dynamics".to_owned(),
            ],
            gaps: vec![
                "No site-specific calibration (BSM1 official is a reference parameter set, not a plant calibration)".to_owned(),
            ],
            next_action: "Maintain CI Table 6 regression; site calibration and GMP uncertainty workflow tracked separately",
        },
        IndustrialStandard {
            id: "iwa-takacs",
            standard: "Takacs et al. 1991 ten-layer hindered settling; BSM1/BSM2 settler parameterisation (Alex et al. 2008)",
            scope: "10-layer secondary clarifier, feed layer, hindered/flocculent flux, v0_max=250 m/d, f_ns=0.00228, X_t=3000 g/m3",
            status: "aligned",
            evidence: vec![
                "0.0.44 replaced the engineering-approximation flux with the top-down IWA/BSM Takacs equations, v0_max cap and non-settleable fraction".to_owned(),
                "Explicit substep integration closes the one-hour layer mass balance to <1e-8 relative error".to_owned(),
                "BSM1 official: effluent TSS 12.23 vs 12.50 mg/L (2.2%) and underflow TSS 6091 vs 6394 mg/L (4.7%), both within the 20% gate".to_owned(),
            ],
            gaps: vec![
                "Soluble components are transported as pass-through rather than 10-layer advection (steady-state equivalent, transient simplification)".to_owned(),
            ],
            next_action: "Add multi-layer soluble transport for dynamic settler transients if required by BSM2 soak",
        },
        IndustrialStandard {
            id: "iwa-asm2d",
            standard: "IWA ASM2d (Henze et al. 1999/2000)",
            scope: "19-component biological phosphorus and nitrogen removal; A2O/whole-plant/parallel trains",
            status: "partial",
            evidence: vec![
                "Implemented 19 components and 21 processes with COD/N/P mass-balance ledgers".to_owned(),
                "Model tests include ASM2d kinetics, conservation and PAC/tertiary paths".to_owned(),
            ],
            gaps: vec![
                "Not yet validated against the full BSM2 plant benchmark (primary clarifier, thickener, ADM1, dewatering, storage)".to_owned(),
                "Parameters are reference sets, not site-calibrated".to_owned(),
            ],
            next_action: "Complete full BSM2 plant parity and calibration workflow",
        },
        IndustrialStandard {
            id: "iwa-adm1",
            standard: "IWA ADM1 (Batstone et al. 2002, IWA STR No. 13)",
            scope: "24 dynamic components + 2 ions, 22 biochemical processes; sludge line, digester, dewatering recycle",
            status: "partial",
            evidence: vec![
                "Standalone CSTR, sludge-line and ASM2d-ADM1 recycle loop are implemented".to_owned(),
                "No BOD5 is fabricated for ADM1 (explicitly absent)".to_owned(),
            ],
            gaps: vec![
                "Not yet integrated into a full BSM2 whole-plant benchmark run".to_owned(),
                "No independent ADM1 benchmark fixture beyond tutorial/sludge-line tests".to_owned(),
            ],
            next_action: "Import/validate official BSM2 ADM1 initial state and evaluation criteria",
        },
        IndustrialStandard {
            id: "iwa-bsm1",
            standard: "IWA BSM1 (Alex et al. 2008) Table 6, 30-day open-loop steady state",
            scope: "5 reactors + 10-layer clarifier, 15 C, KLa 240/240/84 d^-1, 1 min step",
            status: "aligned",
            evidence: vec![
                format!(
                    "Official parameter set passes {bsm1_passed}/{bsm1_gated} gated Table 6 rows (status={})",
                    bsm1.status
                ),
                "The legacy eta_h=0.6/reduced-KLa candidate is withdrawn and marked non-compliant in /api/v1/benchmarks".to_owned(),
                "All 33 report items (24 gated + 9 informational) are reproduced from the official fixture in CI".to_owned(),
            ],
            gaps: if bsm1_failed.is_empty() {
                vec!["No published BSM1 uncertainty certification; this is a deterministic Table 6 gate, not an IWA certificate".to_owned()]
            } else {
                bsm1_failed.iter().map(|metric| format!("Failed Table 6 gate: {metric}")).collect()
            },
            next_action: "Keep Table 6 gate in CI; use bsm2-python oracle for full BSM2 plant parity",
        },
        IndustrialStandard {
            id: "iwa-bsm2",
            standard: "IWA BSM2 (Nopens et al. 2010; Jeppsson et al. 2007)",
            scope: "Full-plant steady-state benchmark (waterline + sludge line + recycle + energy) + default DO controller",
            status: "partial",
            evidence: vec![
                format!(
                    "Full-plant steady-state report status={} official_parity={} scope_complete={}",
                    bsm2.status, bsm2.official_parity, bsm2.scope_complete
                ),
                "Primary clarifier, 5 ASM1 reactors, 10-layer Takacs clarifier, thickener, ADM1 digester, dewatering, recycle storage, default PI DO controller and OCI energy are coupled and benchmarked".to_owned(),
                "Public bsm2-python 0.0.19 / Matlab steady-state y_eff rows pass at np.allclose(rtol=0.3, atol=1.0)".to_owned(),
            ],
            gaps: vec![
                "609-day dynamic influent replay and 245-609 day dynamic evaluation window are not run by the default steady-state CI gate".to_owned(),
                "This is a deterministic public benchmark, not site calibration or third-party certification".to_owned(),
            ],
            next_action: "Add 609-day dynamic replay as an extended scenario; keep the steady-state full-plant gate in CI",
        },
        IndustrialStandard {
            id: "iwa-gmp",
            standard: "IWA Good Modelling Practice (Rieger et al. 2012, IWA STR No. 22)",
            scope: "Model calibration/validation, uncertainty and acceptance reporting",
            status: "gap",
            evidence: vec![
                "Bounded LM calibration reports residuals, FIM/posterior and identifiability diagnostics".to_owned(),
                "Calibration results never auto-apply (requires_approval=true)".to_owned(),
            ],
            gaps: vec![
                "No formal GMP protocol, uncertainty propagation across plant-wide outputs, or independent validation data set".to_owned(),
            ],
            next_action: "Add ISO/IWA GMP checklist and validation/uncertainty report to calibration workflow",
        },
        IndustrialStandard {
            id: "iso-15839",
            standard: "ISO 15839 online water quality analyser performance testing",
            scope: "Online sensor/analyser performance, drift, response time, availability and diagnostics",
            status: "gap",
            evidence: vec![
                "EKF residual gating detects stuck/drift/bias/offline/out-of-range and enforces fail-closed hold".to_owned(),
            ],
            gaps: vec![
                "No ISO 15839 performance-test protocol or sensor acceptance certificate".to_owned(),
                "No wet-lab reference sample comparison or response-time test".to_owned(),
            ],
            next_action: "Add ISO 15839-style sensor qualification fixtures (step response, drift, recovery) and field sample comparison protocol",
        },
        IndustrialStandard {
            id: "iec-62541-opcua",
            standard: "OPC UA (IEC 62541) client security session",
            scope: "Industrial OPC UA read/write/subscribe gateway",
            status: "partial",
            evidence: vec![
                "async-opcua 0.19 client with certificate/key configuration, security policies, username auth and browse/read/write tests".to_owned(),
            ],
            gaps: vec![
                "No OPC UA conformance test or security certification".to_owned(),
                "Real PLC/DCS endpoint acceptance remains a field gate".to_owned(),
            ],
            next_action: "Run an OPC UA conformance profile against a vendor-neutral test server and add IEC 62443 zone/conduit deployment checklist",
        },
        IndustrialStandard {
            id: "modbus-tcp",
            standard: "Modbus Application Protocol V1.1b3 / Modbus TCP V1.0b",
            scope: "Modbus TCP client via tokio-modbus 0.17: FC03 holding-register read + FC06 single-register write",
            status: "partial",
            evidence: vec![
                "tokio-modbus 0.17 (MIT OR Apache-2.0) replaces the hand-written MBAP/PDU codec for FC03 reads and FC06 writes".to_owned(),
                "Loopback integration tests keep strict config validation, transaction-id echo, exception/EOF and real write-path coverage; field_modbus_e2e.py remains the acceptance script".to_owned(),
            ],
            gaps: vec![
                "No independent Modbus conformance certification or TÜV assessment".to_owned(),
                "No IEC 61158/62443 field security assessment, redundant link test or physical PLC/DCS acceptance".to_owned(),
                "FC04/FC16 are not implemented by this gateway path".to_owned(),
            ],
            next_action: "Run vendor-neutral conformance and physical PLC/DCS acceptance; keep loopback regression tests and add FC04/FC16 only with explicit use cases",
        },
        IndustrialStandard {
            id: "mqtt",
            standard: "MQTT 3.1.1 (OASIS) and MQTT 5.0 + Sparkplug B (Eclipse)",
            scope: "Telemetry/command gateway via rumqttc 0.25: TLS/mTLS, SHA-256 cert pinning, QoS 0/1 with manual PUBACK",
            status: "partial",
            evidence: vec![
                "rumqttc 0.25.1 (Apache-2.0) replaces the hand-written MQTT 3.1.1 wire codec; rustls ClientConfig injection preserves CA/mTLS and certificate-pin verification".to_owned(),
                "QoS 1 manual PUBACK is sent after the consumer callback; QoS downgrade rejection, wildcard-topic rejection, TLS/pin options and fake-broker subscribe/consume tests pass".to_owned(),
            ],
            gaps: vec![
                "No MQTT 5.0 features, Sparkplug B state management or independent interoperability certification".to_owned(),
                "No physical broker vendor interoperability test; real field acceptance remains a site gate".to_owned(),
            ],
            next_action: "Add MQTT 5.0/Sparkplug B if required and run broker interoperability plus site acceptance; keep certificate-pin and topic-validation regressions",
        },
        IndustrialStandard {
            id: "iec-62443",
            standard: "IEC 62443 industrial automation and control systems security",
            scope: "Network zones/conduits, least privilege, audit, secure remote access",
            status: "gap",
            evidence: vec![
                "Bearer RBAC, write throttling, hash-chained audit, TLS/mTLS and certificate pinning exist in the product".to_owned(),
            ],
            gaps: vec![
                "No formal zone/conduit architecture, risk assessment, patch SL thresholds or certification".to_owned(),
            ],
            next_action: "Write an IEC 62443 gap assessment and deployment hardening guide before any on-site write activation (0.0.47)",
        },
        IndustrialStandard {
            id: "iec-61508-61511",
            standard: "IEC 61508 / IEC 61511 functional safety (SIS/SIL)",
            scope: "Safety instrumented functions and automatic write interlocks",
            status: "gap",
            evidence: vec![
                "Software guardrails, interlocks, rate limits and fail-closed simulation holds exist; they are not a certified SIS".to_owned(),
            ],
            gaps: vec![
                "No SIL determination, safety requirements specification, proof test or independent assessment".to_owned(),
            ],
            next_action: "Keep SIS/ESD certification as a site gate; never represent software interlocks as SIL-rated",
        },
        IndustrialStandard {
            id: "openapi-3-1",
            standard: "OpenAPI 3.1.0 + RFC 9457 problem details",
            scope: "HTTP API contract and error shape",
            status: "aligned",
            evidence: vec![
                "OpenAPI document is served at /api/openapi.json; authenticated read paths and error codes have regression tests".to_owned(),
            ],
            gaps: vec![
                "No external consumer contract test suite".to_owned(),
            ],
            next_action: "Add schema-validation CI for every API test response",
        },
        IndustrialStandard {
            id: "fmi-3",
            standard: "FMI 3.0 / FMU model exchange",
            scope: "Portable model exchange with other simulation tools",
            status: "gap",
            evidence: vec![
                "No FMU export/import is implemented".to_owned(),
            ],
            gaps: vec![
                "Third-party co-simulation/interchange is unavailable".to_owned(),
            ],
            next_action: "Evaluate an FMI 3.0 Rust/C-ABI wrapper as an optional sidecar after model parity closes",
        },
        IndustrialStandard {
            id: "num-clarabel",
            standard: "Clarabel 0.11.1 (Apache-2.0) conic interior-point solver",
            scope: "MPC quadratic program: bounds, move limits, soft effluent constraints and multi-objective cost",
            status: "aligned",
            evidence: vec![
                "0.0.46 imports Clarabel 0.11.1 from crates.io as a runtime optimizer for the ASM2d MPC module".to_owned(),
                "CI MPC test solves a constrained QP and records solver status/iterations/solve time; a non-solved status falls back to holding current controls".to_owned(),
            ],
            gaps: vec![
                "Not a certified safety PLC solver; MPC remains a simulation-only advisory layer and does not write field actuators".to_owned(),
            ],
            next_action: "Keep solve fallback tests in CI; revisit solver assurance only if automatic field execution is approved",
        },
        IndustrialStandard {
            id: "num-nalgebra",
            standard: "nalgebra 0.35.0 (Apache-2.0) linear algebra",
            scope: "MPC normalized gain matrices, Hessian assembly and QP vector construction",
            status: "aligned",
            evidence: vec![
                "0.0.46 imports nalgebra 0.35.0 and uses DMatrix/DVector for the MPC QP and finite-difference gain matrix".to_owned(),
            ],
            gaps: vec![],
            next_action: "Keep the linear algebra stack on the imported crate; no hand-rolled dense solver",
        },
        IndustrialStandard {
            id: "num-uom",
            standard: "uom 0.38.0 (Apache-2.0 OR MIT) SI units",
            scope: "Typed time, mass-concentration and ratio units at the MPC request boundary",
            status: "aligned",
            evidence: vec![
                "0.0.46 imports uom 0.38.0 and validates the 24-72 h horizon, mg/L DO/effluent limits and recycle ratios through typed quantities".to_owned(),
            ],
            gaps: vec![],
            next_action: "Extend typed units to calibration and reporting boundaries as those modules are touched",
        },
    ];

    standards.sort_by_key(|item| item.id);
    let summary = StandardsSummary {
        aligned: standards
            .iter()
            .filter(|item| item.status == "aligned")
            .count(),
        partial: standards
            .iter()
            .filter(|item| item.status == "partial")
            .count(),
        gap: standards.iter().filter(|item| item.status == "gap").count(),
    };

    StandardsReport {
        version: env!("CARGO_PKG_VERSION"),
        note: "Honest standards registry: status reflects code/tests/benchmarks, not a certification. Imported reference data is used only as a third-party cross-check.",
        summary,
        standards,
        reference_oracles: vec![ReferenceOracle {
            name: "bsm2-python",
            version: "0.0.19",
            license: "BSD-3-Clause",
            path: "rust-v2/fixtures/reference/bsm2-python",
            purpose: "IWA/BSM reference data oracle for BSM1/BSM2 parity work (optional, not a runtime dependency)",
            caveat: "Simulation reference values from another implementation, not statutory plant measurements or IWA certification",
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standards_report_is_honest_and_tracks_known_gaps() {
        let report = industrial_standards_report();
        assert_eq!(report.version, env!("CARGO_PKG_VERSION"));
        assert!(report.summary.aligned >= 1);
        assert!(report.summary.partial >= 1);
        assert!(report.summary.gap >= 1);
        let bsm1 = report
            .standards
            .iter()
            .find(|item| item.id == "iwa-bsm1")
            .expect("bsm1 standard");
        assert_eq!(bsm1.status, "aligned");
        assert!(bsm1
            .evidence
            .iter()
            .any(|line| line.contains("passes 24/24 gated Table 6 rows")));
        let bsm2 = report
            .standards
            .iter()
            .find(|item| item.id == "iwa-bsm2")
            .expect("bsm2 standard");
        assert_eq!(bsm2.status, "partial");
        assert!(bsm2
            .evidence
            .iter()
            .any(|line| line.contains("Primary clarifier")));
        let oracle = &report.reference_oracles[0];
        assert_eq!(oracle.name, "bsm2-python");
        assert_eq!(oracle.license, "BSD-3-Clause");
    }

    #[test]
    fn imported_bsm_oracle_fixtures_are_readable() {
        let const_in =
            include_str!("../../../fixtures/reference/bsm2-python/constinfluent_bsm2.csv");
        assert!(const_in.lines().count() >= 2);
        let asm1 = include_str!("../../../fixtures/reference/bsm2-python/asm1_values_ss_ps.csv");
        assert!(asm1.lines().count() >= 5);
        let notice = include_str!("../../../fixtures/reference/bsm2-python/NOTICE.md");
        assert!(notice.contains("BSD-3-Clause"));
    }
}
