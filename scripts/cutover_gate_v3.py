#!/usr/bin/env python3
"""Automatically re-evaluate the V2 Cutover Gate from machine-readable evidence.

No item is judged by prose or manual edits: every PASS/FAIL is derived from a
JSON evidence file (or live API snapshot) and includes its evidence inline.
Current gate scope:
  - BSM2 benchmark completeness/official parity
  - BOD5 validation (non-null 30 d item + lab validation evidence)
  - 30 d ASM2d COD / SS / TP six-item effluent check
  - wall-clock 24 h soak summary with required fault domains verified
  - rollback drill evidence for this release line

Usage:
  python3 scripts/cutover_gate_v3.py --api http://127.0.0.1:5290 \
      --soak docs/soak-24h-summary.json --out docs/cutover/auto-gate-v0.3.0.json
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

    # 2. BOD5 validation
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
    bod_passed = isinstance(bod_value, (int, float)) and bod_lab_ok
    bod_reasons = []
    if not isinstance(bod_value, (int, float)):
        bod_reasons.append("30 d ASM2d six_items.bod is null/missing (BOD5 not available as a numeric six-item result)")
    if not bod_lab_ok:
        bod_reasons.append("no BOD5 lab-validation evidence (docs/cutover/bod5-validation.json with lab_validated=true)")
    items.append({
        "id": "bod5",
        "title": "BOD5 口径与实测校验",
        "status": "PASS" if bod_passed else "FAIL",
        "criteria": "30 d six_items.bod is numeric AND lab validation evidence has lab_validated=true",
        "evidence": {
            "source": evidence_paths.get("asm2d"),
            "asm2d_six_items_bod": bod_value,
            "asm2d_six_items_complete": asm2d.get("six_items_complete") if isinstance(asm2d, dict) else None,
            "bod5_lab_validation": bod5_validation,
            "benchmark_bod5_proxy": bod_bench_item,
            "reasons": bod_reasons,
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

    # 4. 24 h wall-clock soak
    soak_reasons = []
    if not isinstance(soak, dict):
        soak_reasons.append("docs/soak-24h-summary.json is missing")
    else:
        if soak.get("completed_24h") is not True:
            soak_reasons.append(f"completed_24h is not true (elapsed={soak.get('elapsed_seconds')}s, requested={soak.get('requested_duration_seconds')}s)")
        if float(soak.get("elapsed_seconds") or 0) < 86400:
            soak_reasons.append("elapsed_seconds < 86400")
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
        for fault in ("llm_timeout", "sensor_fault", "queue_full", "service_restart"):
            entry = faults.get(fault)
            if not isinstance(entry, dict) or entry.get("verified") is not True:
                soak_reasons.append(f"fault {fault} not verified")
    soak_passed = not soak_reasons
    items.append({
        "id": "soak_24h",
        "title": "24 h 无人值守 soak + 故障注入",
        "status": "PASS" if soak_passed else "FAIL",
        "criteria": "completed_24h==true AND elapsed>=86400 AND request_failures==0 AND health_failures==0 AND cycles.failed==0 AND llm_timeout/sensor_fault/queue_full/service_restart all verified",
        "evidence": {
            "source": evidence_paths.get("soak"),
            "schema": soak.get("schema") if isinstance(soak, dict) else None,
            "completed_24h": soak.get("completed_24h") if isinstance(soak, dict) else None,
            "elapsed_seconds": soak.get("elapsed_seconds") if isinstance(soak, dict) else None,
            "cycles": soak.get("cycles") if isinstance(soak, dict) else None,
            "faults": soak.get("faults") if isinstance(soak, dict) else None,
            "max_rss_kb": soak.get("max_rss_kb") if isinstance(soak, dict) else None,
            "max_open_fds": soak.get("max_open_fds") if isinstance(soak, dict) else None,
            "reasons": soak_reasons,
        },
    })

    # 5. Rollback drill for the current release line
    rb_reasons = []
    if not isinstance(rollback_drill, dict):
        rb_reasons.append("no rollback drill evidence for v0.3.0 (docs/cutover/rollback-drill-v0.3.0.json missing)")
    else:
        if rollback_drill.get("passed") is not True:
            rb_reasons.append("rollback drill passed is not true")
        for flag in ("old_health_ok", "v2_stop_verified", "old_data_untouched"):
            if rollback_drill.get(flag) is not True:
                rb_reasons.append(f"rollback drill {flag} is not true")
    items.append({
        "id": "rollback_drill",
        "title": "回滚演练（当前版本线）",
        "status": "PASS" if not rb_reasons else "FAIL",
        "criteria": "rollback drill evidence passed==true AND old_health_ok==true AND v2_stop_verified==true AND old_data_untouched==true",
        "evidence": {
            "source": evidence_paths.get("rollback_drill"),
            "drill": rollback_drill,
            "api_rollback_plan_source": evidence_paths.get("api_rollback"),
            "reasons": rb_reasons,
        },
    })

    failed = [item["id"] for item in items if item["status"] != "PASS"]
    passed = not failed
    return {
        "schema": "aquapilot.cutover.auto_gate.v1",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "generated_at_unix": int(time.time()),
        "verdict": "GO" if passed else "NO-GO",
        "cutover_approved": passed,
        "items": items,
        "summary": {
            "passed_items": len(items) - len(failed),
            "failed_items": len(failed),
            "pass_ids": [item["id"] for item in items if item["status"] == "PASS"],
            "fail_ids": failed,
        },
        "standards_ledger": standards.get("summary") if isinstance(standards, dict) else None,
        "note": "Automatically derived from machine-readable evidence only; no hand-edited verdict. Current blocker items are listed under summary.fail_ids.",
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--api", default=None, help="running AquaPilot API base URL")
    parser.add_argument("--benchmarks-file", type=Path, default=None)
    parser.add_argument("--standards-file", type=Path, default=None)
    parser.add_argument("--soak", type=Path, default=ROOT / "docs" / "soak-24h-summary.json")
    parser.add_argument("--asm2d", type=Path, default=ROOT / "docs" / "cutover" / "asm2d-30d-v2-summary.json")
    parser.add_argument("--bod5-validation", type=Path, default=ROOT / "docs" / "cutover" / "bod5-validation.json")
    parser.add_argument("--rollback-drill", type=Path, default=ROOT / "docs" / "cutover" / "rollback-drill-v0.3.0.json")
    parser.add_argument("--api-rollback", type=Path, default=ROOT / "docs" / "cutover" / "api-rollback.json")
    parser.add_argument("--out", type=Path, default=ROOT / "docs" / "cutover" / "auto-gate-v0.3.0.json")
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
