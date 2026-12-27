#!/usr/bin/env python3
"""Release E2E: backfilled history -> auto-lab computed replay variant.

Runs on a fresh release server:
  1. first autolab run -> accepted strategy;
  2. AI closed-loop run adopting that strategy -> decision cycle with changed final_controls;
  3. POST /api/v1/knowledge/backfill -> history entries;
  4. second autolab run -> history_context includes backfilled entries and the
     history_best_replay variant re-simulated by the current ASM2d plant, with
     historical_replay_evaluated check and knowledge evidence persisted.

No field write is claimed; all runs are simulation_only=true.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def request_json(method: str, url: str, payload: dict | None = None, timeout: float = 120.0):
    data = None if payload is None else json.dumps(payload).encode()
    request = urllib.request.Request(url, data=data, method=method)
    if data is not None:
        request.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else {}
    except urllib.error.HTTPError as error:
        raw = error.read()
        try:
            body = json.loads(raw)
        except json.JSONDecodeError:
            body = {"raw": raw.decode("utf-8", "replace")[:1000]}
        return error.code, body
    except Exception as error:  # noqa: BLE001
        return 0, {"error": str(error)}


def wait_health(base: str, process: subprocess.Popen, timeout: float = 20.0):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"v2 exited early: {process.returncode}")
        status, body = request_json("GET", f"{base}/api/health", timeout=2.0)
        if status == 200:
            return body
        time.sleep(0.2)
    raise RuntimeError("health timeout")


def wait_cycle(base: str, accepted: dict, timeout: float = 120.0):
    job_id = accepted.get("id")
    status = accepted.get("status")
    body = accepted
    deadline = time.monotonic() + timeout
    while job_id and time.monotonic() < deadline:
        http_status, detail = request_json("GET", f"{base}/api/v1/ai/cycles/{job_id}", timeout=10.0)
        if http_status == 200:
            body = detail
            status = detail.get("status")
            if status not in ("queued", "running"):
                break
        time.sleep(0.4)
    return status, body


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--v2-bin",
        type=Path,
        default=ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2",
    )
    parser.add_argument("--port", type=int, default=5333)
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "docs" / "cutover" / "history-replay-autolab-v0.2.3.json",
    )
    args = parser.parse_args()

    result: dict = {
        "schema": "aquapilot.autolab.history_replay.v1",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "passed": False,
        "note": (
            "Backfilled historical decision controls are validated against field interlock bounds and "
            "re-simulated by the current ASM2d full plant as the history_best_replay variant; historical "
            "records are context, not accepted conclusions; simulation_only=true field_write=false."
        ),
        "checks": {},
    }
    base = f"http://127.0.0.1:{args.port}"
    process = None
    with tempfile.TemporaryDirectory(prefix="aquapilot-history-replay-") as temp_dir:
        temp = Path(temp_dir)
        log_path = temp / "v2.log"
        db_path = temp / "history.sqlite"
        try:
            with log_path.open("wb") as log_handle:
                process = subprocess.Popen(
                    [
                        str(args.v2_bin), "serve",
                        "--bind", f"127.0.0.1:{args.port}",
                        "--db", str(db_path),
                        "--queue-capacity", "8",
                    ],
                    cwd=str(ROOT),
                    stdout=log_handle,
                    stderr=subprocess.STDOUT,
                    start_new_session=True,
                )
                health = wait_health(base, process)
                result["checks"]["health"] = health

                first_status, first = request_json(
                    "POST",
                    f"{base}/api/v1/autolab/runs",
                    {"name": "v0.2.3 seed accepted strategy", "model": "asm2d", "duration_min": 1440},
                )
                result["checks"]["first_autolab"] = {
                    "status": first_status,
                    "id": first.get("id"),
                    "strategy_id": (first.get("strategy_candidate") or {}).get("id"),
                    "strategy_status": (first.get("strategy_candidate") or {}).get("status"),
                    "history_context": first.get("history_context"),
                }
                accepted_strategy = bool(
                    first_status == 201
                    and (first.get("strategy_candidate") or {}).get("status") == "accepted"
                )

                cycle_status, accepted_cycle = request_json(
                    "POST",
                    f"{base}/api/v1/ai/cycles",
                    {
                        "name": "v0.2.3 history source cycle",
                        "model": "asm2d",
                        "mode": "auto",
                        "cycles": 2,
                    },
                )
                final_status, cycle = wait_cycle(base, accepted_cycle)
                summary = cycle.get("summary") or {}
                result["checks"]["source_cycle"] = {
                    "http_status": cycle_status,
                    "accepted_status": accepted_cycle.get("status"),
                    "final_status": final_status,
                    "id": cycle.get("id"),
                    "executed_actions": summary.get("executed_actions"),
                    "initial_controls": summary.get("initial_controls"),
                    "final_controls": summary.get("final_controls"),
                    "strategy_adopted": summary.get("strategy_adopted"),
                    "field_write": summary.get("field_write"),
                }

                backfill_status, backfill = request_json(
                    "POST", f"{base}/api/v1/knowledge/backfill", {"limit": 50}
                )
                result["checks"]["backfill"] = {
                    "status": backfill_status,
                    "result": backfill,
                }

                second_status, second = request_json(
                    "POST",
                    f"{base}/api/v1/autolab/runs",
                    {"name": "v0.2.3 history replay autolab", "model": "asm2d", "duration_min": 1440},
                )
                history = second.get("history_context") or {}
                variants = second.get("variants") or []
                replay_variants = [
                    {
                        "name": variant.get("name"),
                        "rank": variant.get("rank"),
                        "pareto_optimal": variant.get("pareto_optimal"),
                        "controls": variant.get("controls"),
                        "feasible": (variant.get("outcome") or {}).get("feasible"),
                        "cost": (variant.get("outcome") or {}).get("cost"),
                    }
                    for variant in variants
                    if variant.get("name") == "history_best_replay"
                ]
                checks = (second.get("strategy_candidate") or {}).get("checks") or []
                historical_check = [
                    check for check in checks if check.get("name") == "historical_replay_evaluated"
                ]
                result["checks"]["second_autolab"] = {
                    "status": second_status,
                    "id": second.get("id"),
                    "history_context": history,
                    "replay_variants": replay_variants,
                    "variant_names": [variant.get("name") for variant in variants],
                    "historical_check": historical_check,
                    "strategy_status": (second.get("strategy_candidate") or {}).get("status"),
                    "best_variant": second.get("best_variant"),
                    "simulation_only": second.get("simulation_only"),
                    "field_write": second.get("field_write"),
                }
                detail_ok = False
                if second_status == 201 and second.get("id"):
                    detail_status, detail = request_json(
                        "GET", f"{base}/api/v1/autolab/runs/{second['id']}"
                    )
                    detail_result = detail.get("result") if isinstance(detail, dict) else None
                    detail_ok = bool(
                        detail_status == 200
                        and isinstance(detail_result, dict)
                        and (detail_result.get("history_context") or {}).get("replay_variant")
                        == "history_best_replay"
                    )
                result["checks"]["detail_persisted_history_context"] = detail_ok

                result["passed"] = bool(
                    isinstance(health.get("version"), str)
                    and bool(health.get("version"))
                    and accepted_strategy
                    and final_status == "succeeded"
                    and summary.get("field_write") is False
                    and int(backfill.get("inserted_decision_cycles") or 0) >= 1
                    and second_status == 201
                    and history.get("backfilled_entries", 0) >= 1
                    and history.get("replay_variant") == "history_best_replay"
                    and str(history.get("replay_source_entry") or "").startswith("kn-hist-dc-")
                    and bool(replay_variants)
                    and bool(historical_check)
                    and historical_check[0].get("passed") is True
                    and second.get("simulation_only") is True
                    and second.get("field_write") is False
                    and detail_ok
                )
        finally:
            if process is not None and process.poll() is None:
                process.send_signal(signal.SIGTERM)
                try:
                    process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)
            result["checks"]["v2_log_tail"] = log_path.read_text(errors="replace")[-1200:]

    args.out.parent.mkdir(parents=True, exist_ok=True)
    tmp = args.out.with_suffix(args.out.suffix + ".tmp")
    tmp.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(args.out)
    print(json.dumps({
        "out": str(args.out),
        "passed": result["passed"],
        "version": result["checks"].get("health", {}).get("version"),
        "backfill_inserted_decision_cycles": result["checks"].get("backfill", {}).get("result", {}).get("inserted_decision_cycles"),
        "replay_variant": result["checks"].get("second_autolab", {}).get("history_context", {}).get("replay_variant"),
        "replay_source": result["checks"].get("second_autolab", {}).get("history_context", {}).get("replay_source_entry"),
        "replay_rank": (result["checks"].get("second_autolab", {}).get("replay_variants") or [{}])[0].get("rank"),
    }, ensure_ascii=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
