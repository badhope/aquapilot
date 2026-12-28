#!/usr/bin/env python3
"""Automatically re-evaluate the V2 Cutover Gate from machine-readable evidence.

No item is judged by prose or manual edits: every PASS/FAIL is derived from a
JSON evidence file (or live API snapshot) and includes its evidence inline.
Current gate scope (items carry `owner`):
  - developer-owned capability gates: BSM2 full-plant benchmark, BOD5 model output
    evidence, 30 d ASM2d COD/SS/TP six-item check, wall-clock 24 h soak with
    fault domains, V2 backup/restore rollback drill for this release line;
  - site-owner / third-party gates: same-plant BOD5 lab validation, physical
    PLC/DCS commissioning & site network assessment, formal standards certification.
    These need operator/owner data, hardware or certificates — not developer-supplied
    private data. The developer can import/analyze provided data and use synthetic
    or public historical datasets for testing only.

The summary reports developer_ready / software_capability_ready separately from
site_owner_ready / site_acceptance_ready; production Cutover GO still requires
all gates to pass.

Usage:
  python3 scripts/cutover_gate_v3.py --api http://127.0.0.1:5290 \
      --soak docs/soak-24h-summary.json --out docs/cutover/auto-gate-v0.2.25.json
  python3 scripts/cutover_gate_v3.py --benchmarks-file /tmp/benchmarks.json \
      --out /tmp/gate.json
"""
from __future__ import annotations

import argparse
import json
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_ROLLBACK_DRILL = ROOT / "docs" / "cutover" / "rollback-drill-v0.2.25.json"
DEFAULT_GATE_OUT = ROOT / "docs" / "cutover" / "auto-gate-v0.2.25.json"
DEVELOPER_OWNER = "developer"
SITE_OWNER = "site_owner"
SITE_OWNER_NOTE = (
    "Operator/owner or third-party responsibility: real plant influent/topology/lab data, "
    "physical PLC/DCS commissioning and network-zone assessment, formal standards certificates. "
    "The software developer supplies the software capability, reproducible synthetic/public "
    "fixtures and historical-data tests; the developer does not supply the plant's private data "
    "or sign for the operator/third party."
)


def read_json(path: Path):
    try:
        return json.loads(path.read_text()), None
    except FileNotFoundError:
        return None, f"missing file: {path}"
    except (OSError, json.JSONDecodeError) as error:
        return None, f"cannot read {path}: {error}"


def fetch_json(base: str, path: str):
    url = base.rstrip("/") + path
    try:
        with urllib.request.urlopen(url, timeout=120) as response:
            return json.loads(response.read()), None
    except Exception as error:  # noqa: BLE001 - evidence must record failures
        return None, f"cannot fetch {url}: {error}"


def write_json(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(path)


def evaluate(
    *,
    benchmarks: dict | None,
    standards: dict | None,
    soak: dict | None,
    asm2d: dict | None,
    bod5_validation: dict | None,
    rollback_drill: dict | None,
    evidence_paths: dict,
    benchmarks_error: str | None = None,
) -> dict:
    items = []

    # 1. BSM2 benchmark
    bsm2 = None
    if isinstance(benchmarks, dict):
        for key in ("reports", "benchmarks", "items"):
            values = benchmarks.get(key)
            if isinstance(values, list):
                for report in values:
                    if not isinstance(report, dict):
                        continue
                    rid = str(report.get("id") or report.get("name") or "")
                    if "bsm2" in rid.lower():
                        bsm2 = report
                        break
                if bsm2 is not None:
                    break
        if bsm2 is None and any(
            k for k in ("official_parity", "scope_complete", "missing_modules") if k in benchmarks
        ):
            bsm2 = benchmarks
    if bsm2 is None:
        items.append({
            "id": "bsm2_full_plant",
            "owner": DEVELOPER_OWNER,
            "title": "BSM2 全厂基准（水线 + 泥线 + 能量）",
            "status": "FAIL",
            "criteria": "status==pass AND official_parity==true AND scope_complete==true",
            "evidence": {
                "source": evidence_paths.get("benchmarks"),
                "error": benchmarks_error or "no BSM2 benchmark report found in benchmarks payload",
            },
        })
    else:
        missing = bsm2.get("missing_modules") or []
        passed = (
            bsm2.get("status") == "pass"
            and bsm2.get("official_parity") is True
            and bsm2.get("scope_complete") is True
        )
        items.append({
            "id": "bsm2_full_plant",
            "owner": DEVELOPER_OWNER,
            "title": "BSM2 全厂基准（水线 + 泥线 + 能量）",
            "status": "PASS" if passed else "FAIL",
            "criteria": "status==pass AND official_parity==true AND scope_complete==true",
            "evidence": {
                "source": evidence_paths.get("benchmarks"),
                "report_id": bsm2.get("id") or bsm2.get("name"),
                "status": bsm2.get("status"),
                "official_parity": bsm2.get("official_parity"),
                "scope_complete": bsm2.get("scope_complete"),
                "missing_modules_count": len(missing) if isinstance(missing, list) else None,
                "missing_modules": missing,
                "note": bsm2.get("note") or bsm2.get("notes"),
            },
        })

    # 2a. BOD5 model evidence (developer-owned software output)
    # 2b. BOD5 lab validation (operator/owner-owned real data gate)
    asm2d_six = {}
    if isinstance(asm2d, dict):
        asm2d_six = asm2d.get("six_items") or {}
    bod_value = asm2d_six.get("bod") if isinstance(asm2d_six, dict) else None
    bod_lab_ok = isinstance(bod5_validation, dict) and bod5_validation.get("lab_validated") is True
    bod_bench_item = None
    if isinstance(benchmarks, dict):
        for key in ("reports", "benchmarks", "items"):
            values = benchmarks.get(key)
            if isinstance(values, list):
                for report in values:
                    if not isinstance(report, dict):
                        continue
                    for item in report.get("items") or []:
                        if isinstance(item, dict) and "BOD5" in str(item.get("metric", "")):
                            bod_bench_item = {
                                "report": report.get("id") or report.get("name"),
                                "metric": item.get("metric"),
                                "value": item.get("value"),
                                "note": item.get("note"),
                            }
                            break
                    if bod_bench_item:
                        break
            if bod_bench_item:
                break
    bod_has_value = isinstance(bod_value, (int, float))
    bod_complete = isinstance(asm2d, dict) and asm2d.get("six_items_complete") is True
    bod_model_passed = bod_has_value and bod_complete
    bod_model_reasons = []
    if not bod_has_value:
        bod_model_reasons.append("30 d ASM2d six_items.bod is null/missing (BOD5 not available as a numeric six-item result)")
    if not bod_complete:
        bod_model_reasons.append("30 d ASM2d six_items_complete is not true")
    items.append({
        "id": "bod5_model_evidence",
        "owner": DEVELOPER_OWNER,
        "title": "BOD5 模型输出口径（六项中的数值代理）",
        "status": "PASS" if bod_model_passed else "FAIL",
        "criteria": "30 d six_items.bod is numeric AND six_items_complete==true (model-derived CBOD5 proxy, not lab measurement)",
        "evidence": {
            "source": evidence_paths.get("asm2d"),
            "asm2d_six_items_bod": bod_value,
            "asm2d_six_items_complete": asm2d.get("six_items_complete") if isinstance(asm2d, dict) else None,
            "benchmark_bod5_proxy": bod_bench_item,
            "reasons": bod_model_reasons,
            "note": "Model-derived BOD5 proxy is a software capability output; it is not claimed as a laboratory measurement.",
        },
    })
    bod_lab_reasons = []
    if not bod_lab_ok:
        bod_lab_reasons.append("no BOD5 lab-validation evidence (docs/cutover/bod5-validation.json with lab_validated=true); operator/owner must supply same-plant lab data")
    items.append({
        "id": "bod5_lab_validation",
        "owner": SITE_OWNER,
        "title": "BOD5 实验室/同厂实测校验（现场数据门）",
        "status": "PASS" if bod_lab_ok else "PENDING_SITE_DATA",
        "criteria": "docs/cutover/bod5-validation.json has lab_validated=true from real same-plant laboratory measurements",
        "evidence": {
            "source": evidence_paths.get("bod5_validation"),
            "bod5_lab_validation": bod5_validation,
            "reasons": bod_lab_reasons,
            "note": "Operator/owner-owned data gate: developer can import the operator's lab data and run analysis, but cannot supply or invent the plant's real BOD5 lab measurements; publicly available datasets may be used as historical tests only.",
        },
    })

    # 3. 30 d COD / SS / TP
    limits = {"cod": 50.0, "ss": 10.0, "tp": 0.5}
    values = {}
    if isinstance(asm2d, dict):
        six = asm2d.get("six_items") or {}
        if isinstance(six, dict):
            values = {k: six.get(k) for k in ("cod", "ss", "tp")}
    duration_ok = isinstance(asm2d, dict) and asm2d.get("status") == "succeeded" and float(asm2d.get("duration_min") or 0) >= 43200
    complete_ok = isinstance(asm2d, dict) and asm2d.get("six_items_complete") is True
    metrics_ok = all(
        isinstance(values.get(k), (int, float)) and values[k] <= limits[k]
        for k in ("cod", "ss", "tp")
    )
    thirty_passed = duration_ok and complete_ok and metrics_ok
    thirty_reasons = []
    if not duration_ok:
        thirty_reasons.append("30 d run evidence missing/not succeeded")
    if not complete_ok:
        thirty_reasons.append("six_items_complete is false (BOD5 missing; six items not simultaneous)")
    for key in ("cod", "ss", "tp"):
        value = values.get(key)
        if not isinstance(value, (int, float)):
            thirty_reasons.append(f"{key} missing")
        elif value > limits[key]:
            thirty_reasons.append(f"{key}={value:.4g} > {limits[key]}")
    items.append({
        "id": "thirty_day_cod_ss_tp",
        "owner": DEVELOPER_OWNER,
        "title": "30 天 ASM2d COD / SS / TP 六项对照",
        "status": "PASS" if thirty_passed else "FAIL",
        "criteria": "status==succeeded AND duration_min>=43200 AND six_items_complete==true AND cod<=50 AND ss<=10 AND tp<=0.5",
        "evidence": {
            "source": evidence_paths.get("asm2d"),
            "experiment_id": asm2d.get("experiment_id") if isinstance(asm2d, dict) else None,
            "duration_min": asm2d.get("duration_min") if isinstance(asm2d, dict) else None,
            "six_items": {k: (asm2d or {}).get("six_items", {}).get(k) for k in ("cod", "ss", "nh4_n", "tn", "tp", "bod")} if isinstance(asm2d, dict) else None,
            "limits": limits,
            "reasons": thirty_reasons,
        },
    })

    # 4. 24 h equivalent soak: real wall-clock 24 h OR transparent accelerated
    # equivalent (compressed hourly batches + repeated fault rounds), never
    # pretending the short wall-clock run is a real 24 h run.
    soak_reasons = []
    mode = "wall_clock"
    if not isinstance(soak, dict):
        soak_reasons.append("docs/soak-24h-summary.json is missing")
    else:
        mode = str(soak.get("mode") or "wall_clock")
        wall_ok = bool(
            soak.get("completed_24h") is True
            and float(soak.get("elapsed_seconds") or 0) >= 86400
        )
        accel = soak.get("acceleration") if isinstance(soak.get("acceleration"), dict) else {}
        accel_ok = bool(
            mode == "accelerated_equivalent_24h"
            and soak.get("equivalent_24h") is True
            and accel.get("passed") is True
        )
        if not wall_ok and not accel_ok:
            if mode == "accelerated_equivalent_24h":
                soak_reasons.append(
                    f"accelerated equivalent_24h is not true (passed={accel.get('passed')}, reasons={accel.get('reasons')})"
                )
            else:
                soak_reasons.append(
                    f"completed_24h is not true and mode is not accelerated_equivalent_24h (elapsed={soak.get('elapsed_seconds')}s, requested={soak.get('requested_duration_seconds')}s)"
                )
        if soak.get("request_failures", 1) != 0:
            soak_reasons.append(f"request_failures={soak.get('request_failures')}")
        if soak.get("health_failures", 1) != 0:
            soak_reasons.append(f"health_failures={soak.get('health_failures')}")
        cycles = soak.get("cycles") or {}
        if cycles.get("failed", 1) != 0:
            soak_reasons.append(f"ai_cycles.failed={cycles.get('failed')}")
        if int(cycles.get("succeeded") or 0) <= 0:
            soak_reasons.append("no succeeded AI cycles")
        faults = soak.get("faults") or {}
        min_required = 1
        if mode == "accelerated_equivalent_24h":
            target = accel.get("target") if isinstance(accel.get("target"), dict) else {}
            rounds = int(target.get("fault_rounds") or 0)
            checks = accel.get("observed") if isinstance(accel.get("observed"), dict) else {}
            if int(checks.get("batches_completed") or 0) < int(target.get("batches") or 0):
                soak_reasons.append("accelerated batches_completed below target")
            if int(checks.get("cycles_completed") or 0) < int(target.get("decision_cycles") or 0):
                soak_reasons.append("accelerated decision cycles below target")
            if int(checks.get("fault_rounds_verified") or 0) < rounds:
                soak_reasons.append("accelerated fault rounds_verified below target")
            if int(checks.get("service_restarts") or 0) < int(target.get("fault_rounds") or 0):
                soak_reasons.append("accelerated service restarts below target")
            min_required = max(1, rounds)
        for fault in ("llm_timeout", "sensor_fault", "queue_full", "service_restart"):
            entry = faults.get(fault)
            if not isinstance(entry, dict) or entry.get("verified") is not True:
                soak_reasons.append(f"fault {fault} not verified")
            elif mode == "accelerated_equivalent_24h" and int(entry.get("verified_count") or 0) < min_required:
                soak_reasons.append(
                    f"fault {fault} verified_count={entry.get('verified_count')} < {min_required}"
                )
    soak_passed = not soak_reasons
    items.append({
        "id": "soak_24h",
        "owner": DEVELOPER_OWNER,
        "title": "24 h 无人值守 soak + 故障注入（真实 24 h 或加速等效）",
        "status": "PASS" if soak_passed else "FAIL",
        "criteria": "(mode==wall_clock AND completed_24h==true AND elapsed>=86400) OR (mode==accelerated_equivalent_24h AND equivalent_24h==true AND acceleration.passed==true) AND request_failures==0 AND health_failures==0 AND cycles.failed==0 AND llm_timeout/sensor_fault/queue_full/service_restart all verified (accelerated requires target fault rounds)",
        "evidence": {
            "source": evidence_paths.get("soak"),
            "schema": soak.get("schema") if isinstance(soak, dict) else None,
            "mode": mode,
            "completed_24h": soak.get("completed_24h") if isinstance(soak, dict) else None,
            "equivalent_24h": soak.get("equivalent_24h") if isinstance(soak, dict) else None,
            "elapsed_seconds": soak.get("elapsed_seconds") if isinstance(soak, dict) else None,
            "acceleration": soak.get("acceleration") if isinstance(soak, dict) else None,
            "cycles": soak.get("cycles") if isinstance(soak, dict) else None,
            "ai_totals": soak.get("ai_totals") if isinstance(soak, dict) else None,
            "faults": soak.get("faults") if isinstance(soak, dict) else None,
            "max_rss_kb": soak.get("max_rss_kb") if isinstance(soak, dict) else None,
            "max_open_fds": soak.get("max_open_fds") if isinstance(soak, dict) else None,
            "reasons": soak_reasons,
        },
    })

    # 5. Rollback/recovery drill for the current release line (V2 backup/restore)
    rb_reasons = []
    if not isinstance(rollback_drill, dict):
        rb_reasons.append(
            "no rollback drill evidence for current release "
            "(docs/cutover/rollback-drill-v0.2.25.json missing)"
        )
    else:
        if rollback_drill.get("schema") != "aquapilot.cutover.rollback_drill.v2":
            rb_reasons.append("rollback drill schema is not aquapilot.cutover.rollback_drill.v2")
        if rollback_drill.get("passed") is not True:
            rb_reasons.append("rollback drill passed is not true")
        for flag in ("v2_stop_verified", "backup_restore_verified", "data_preserved"):
            if rollback_drill.get(flag) is not True:
                rb_reasons.append(f"rollback drill {flag} is not true")
    items.append({
        "id": "rollback_drill",
        "owner": DEVELOPER_OWNER,
        "title": "回滚演练（当前版本线：V2 备份恢复）",
        "status": "PASS" if not rb_reasons else "FAIL",
        "criteria": "rollback drill schema==aquapilot.cutover.rollback_drill.v2 AND passed==true AND v2_stop_verified==true AND backup_restore_verified==true AND data_preserved==true",
        "evidence": {
            "source": evidence_paths.get("rollback_drill"),
            "drill": rollback_drill,
            "api_rollback_plan_source": evidence_paths.get("api_rollback"),
            "reasons": rb_reasons,
        },
    })

    # 6. Site-owner / third-party acceptance gates (not software-developer deliverables)
    items.append({
        "id": "physical_field_commissioning",
        "owner": SITE_OWNER,
        "title": "物理 PLC/DCS 现场联调与投运确认",
        "status": "PENDING_SITE_DATA",
        "criteria": "signed on-site commissioning record covering physical PLC/DCS, point/address table, network segregation and IEC 62443 site assessment",
        "evidence": {
            "source": "operator/owner site acceptance (not included in the developer repo)",
            "note": "Loopback Modbus TCP protocol E2E is developer evidence only; no physical hardware exists in the developer environment.",
        },
    })
    items.append({
        "id": "standards_certification",
        "owner": SITE_OWNER,
        "title": "第三方标准/合规认证（GMP/ISO 15839/IEC 62443/IEC 61508-61511/FMI 3）",
        "status": "PENDING_SITE_DATA",
        "criteria": "third-party assessment/certificate or operator-approved equivalence evidence",
        "evidence": {
            "standards_ledger": standards.get("summary") if isinstance(standards, dict) else None,
            "note": "Standards ledger is self-assessed code evidence, not a third-party certificate; certification/assessment is operator/third-party owned.",
        },
    })

    failed = [item["id"] for item in items if item["status"] != "PASS"]
    passed = not failed
    developer_items = [item for item in items if item.get("owner") == DEVELOPER_OWNER]
    site_items = [item for item in items if item.get("owner") == SITE_OWNER]
    developer_pending = [item["id"] for item in developer_items if item["status"] != "PASS"]
    site_pending = [item["id"] for item in site_items if item["status"] != "PASS"]
    developer_ready = not developer_pending
    site_ready = not site_pending
    return {
        "schema": "aquapilot.cutover.auto_gate.v1",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "generated_at_unix": int(time.time()),
        "verdict": "GO" if passed else "NO-GO",
        "cutover_approved": passed,
        "software_capability_ready": developer_ready,
        "site_acceptance_ready": site_ready,
        "items": items,
        "summary": {
            "passed_items": len(items) - len(failed),
            "failed_items": len(failed),
            "pass_ids": [item["id"] for item in items if item["status"] == "PASS"],
            "fail_ids": failed,
            "developer_passed": len(developer_items) - len(developer_pending),
            "developer_total": len(developer_items),
            "developer_pending_ids": developer_pending,
            "developer_ready": developer_ready,
            "site_owner_passed": len(site_items) - len(site_pending),
            "site_owner_total": len(site_items),
            "site_owner_pending_ids": site_pending,
            "site_owner_ready": site_ready,
            "software_capability_ready": developer_ready,
            "site_acceptance_ready": site_ready,
        },
        "standards_ledger": standards.get("summary") if isinstance(standards, dict) else None,
        "responsibility_note": SITE_OWNER_NOTE,
        "note": "Automatically derived from machine-readable evidence only; no hand-edited verdict. developer-owned capability gates and site-owner/third-party acceptance gates are both listed in items with owner; production Cutover GO still requires all gates including site-owned ones.",
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--api", default=None, help="running AquaPilot API base URL")
    parser.add_argument("--benchmarks-file", type=Path, default=None)
    parser.add_argument("--standards-file", type=Path, default=None)
    parser.add_argument("--soak", type=Path, default=ROOT / "docs" / "soak-24h-summary.json")
    parser.add_argument("--asm2d", type=Path, default=ROOT / "docs" / "cutover" / "asm2d-30d-v2-summary.json")
    parser.add_argument("--bod5-validation", type=Path, default=ROOT / "docs" / "cutover" / "bod5-validation.json")
    parser.add_argument("--rollback-drill", type=Path, default=DEFAULT_ROLLBACK_DRILL)
    parser.add_argument("--api-rollback", type=Path, default=ROOT / "docs" / "cutover" / "api-rollback.json")
    parser.add_argument("--out", type=Path, default=DEFAULT_GATE_OUT)
    args = parser.parse_args()

    benchmarks = None
    standards = None
    benchmarks_error = None
    benchmarks_source = None
    standards_source = None
    if args.benchmarks_file:
        benchmarks, error = read_json(args.benchmarks_file)
        benchmarks_error = error
        benchmarks_source = str(args.benchmarks_file)
    elif args.api:
        benchmarks, benchmarks_error = fetch_json(args.api, "/api/v1/benchmarks")
        benchmarks_source = args.api.rstrip("/") + "/api/v1/benchmarks"
    else:
        benchmarks_error = "no --api or --benchmarks-file provided"
    if args.standards_file:
        standards, _ = read_json(args.standards_file)
        standards_source = str(args.standards_file)
    elif args.api:
        standards, _ = fetch_json(args.api, "/api/v1/standards/industrial")
        standards_source = args.api.rstrip("/") + "/api/v1/standards/industrial"

    soak, _ = read_json(args.soak)
    asm2d, _ = read_json(args.asm2d)
    bod5_validation, _ = read_json(args.bod5_validation)
    rollback_drill, _ = read_json(args.rollback_drill)
    result = evaluate(
        benchmarks=benchmarks,
        standards=standards,
        soak=soak,
        asm2d=asm2d,
        bod5_validation=bod5_validation,
        rollback_drill=rollback_drill,
        evidence_paths={
            "benchmarks": benchmarks_source,
            "standards": standards_source,
            "soak": str(args.soak),
            "asm2d": str(args.asm2d),
            "bod5_validation": str(args.bod5_validation),
            "rollback_drill": str(args.rollback_drill),
            "api_rollback": str(args.api_rollback),
        },
        benchmarks_error=benchmarks_error,
    )
    write_json(args.out, result)
    print(json.dumps({
        "verdict": result["verdict"],
        "cutover_approved": result["cutover_approved"],
        "passed_items": result["summary"]["passed_items"],
        "failed_items": result["summary"]["failed_items"],
        "fail_ids": result["summary"]["fail_ids"],
        "out": str(args.out),
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
