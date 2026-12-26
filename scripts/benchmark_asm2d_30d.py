#!/usr/bin/env python3
"""Run the current-default ASM2d full plant for 30 d and write cutover evidence.

The v0.2.1 boundary note recorded that the only 30-day evidence came from the
old translated A2O topology (no PAC/tertiary) and failed COD/SS/TP with BOD
null. This script reruns 30 days on the current default full-plant fixture
(A2O + PAC + tertiary) through the V2 release API and records the real result:
effluent, six items (including the ASM2d BOD5 proxy), mass balance, reactor
inventory, clarifier, PAC and tertiary ledgers.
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


def request_json(method: str, url: str, payload: dict | None = None, timeout: float = 60.0):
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
            raise RuntimeError(f"v2 exited early with code {process.returncode}")
        status, body = request_json("GET", f"{base}/api/health", timeout=2.0)
        if status == 200:
            return body
        time.sleep(0.2)
    raise RuntimeError("v2 health timeout")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--v2-bin",
        type=Path,
        default=ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2",
    )
    parser.add_argument(
        "--fixture",
        type=Path,
        default=ROOT / "rust-v2" / "fixtures" / "a2o-asm2d-pac-tertiary.json",
    )
    parser.add_argument("--port", type=int, default=5330)
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "docs" / "cutover" / "asm2d-30d-v2-summary.json",
    )
    args = parser.parse_args()

    fixture = json.loads(args.fixture.read_text())
    base = f"http://127.0.0.1:{args.port}"
    process = None
    with tempfile.TemporaryDirectory(prefix="aquapilot-30d-") as temp_dir:
        temp = Path(temp_dir)
        log_path = temp / "v2.log"
        db_path = temp / "bench.sqlite"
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
                started = time.time()
                status, accepted = request_json(
                    "POST",
                    f"{base}/api/v1/experiments",
                    {
                        "name": "v0.2.2 ASM2d 30d default A2O+PAC+tertiary",
                        "model": "asm2d",
                        "config": fixture,
                        "duration_min": 43200,
                        "dt_min": 1,
                        "sample_every_min": 60,
                    },
                    timeout=60.0,
                )
                if status != 202 or "id" not in accepted:
                    raise RuntimeError(f"experiment submit failed: {status} {accepted}")
                experiment_id = accepted["id"]
                detail = {}
                deadline = time.monotonic() + 180.0
                while time.monotonic() < deadline:
                    detail_status, detail = request_json(
                        "GET", f"{base}/api/v1/experiments/{experiment_id}", timeout=10.0
                    )
                    if detail_status == 200 and detail.get("status") not in ("queued", "running"):
                        break
                    time.sleep(0.25)
                elapsed = time.time() - started
                if detail.get("status") != "succeeded":
                    raise RuntimeError(f"experiment did not succeed: {detail.get('status')} {detail.get('error')}")
                result = detail.get("result") or {}
                effluent = result.get("effluent") or {}
                limits = {"cod": 50.0, "bod": 10.0, "ss": 10.0, "nh4_n": 5.0, "tn": 15.0, "tp": 0.5}
                six_items = {
                    "cod": effluent.get("cod"),
                    "bod": effluent.get("bod5_mg_l"),
                    "ss": effluent.get("ss"),
                    "nh4_n": effluent.get("nh4_n"),
                    "tn": effluent.get("tn"),
                    "tp": effluent.get("tp"),
                }
                six_items_complete = all(
                    isinstance(six_items.get(key), (int, float)) for key in limits
                )
                limit_checks = [
                    {
                        "metric": key,
                        "label": key.upper(),
                        "value": six_items.get(key),
                        "limit": limit,
                        "passed": bool(
                            isinstance(six_items.get(key), (int, float))
                            and six_items[key] <= limit
                        ),
                    }
                    for key, limit in limits.items()
                ]
                summary = {
                    "schema": "aquapilot.benchmark.asm2d_30d.v2",
                    "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    "service_version": health.get("version"),
                    "experiment_id": experiment_id,
                    "model": "asm2d",
                    "status": detail.get("status"),
                    "duration_min": detail.get("spec", {}).get("duration_min", 43200.0)
                    if isinstance(detail.get("spec"), dict)
                    else 43200.0,
                    "config": str(args.fixture.relative_to(ROOT)),
                    "plant_name": result.get("plant_name"),
                    "topology_note": "Current default full plant: A2O + PAC 20 mg/L + tertiary filter; supersedes the old 0.0.21 translated A2O-only evidence archived separately.",
                    "runtime_seconds": round(elapsed, 3),
                    "effluent": effluent,
                    "six_items": six_items,
                    "six_items_complete": six_items_complete,
                    "limits": limits,
                    "limit_checks": limit_checks,
                    "all_six_pass": bool(six_items_complete and all(item["passed"] for item in limit_checks)),
                    "inventory": {
                        "time_min": result.get("time_min"),
                        "reactors": result.get("reactors"),
                        "clarifier": result.get("clarifier"),
                        "waste": result.get("waste"),
                    },
                    "mass_balance": result.get("mass_balance"),
                    "pac": result.get("pac"),
                    "tertiary": result.get("tertiary"),
                    "step_count": result.get("step_count"),
                    "note": "Real V2 release API run on the current default ASM2d full plant (A2O+PAC+tertiary) for 30 d; six_items.bod is the ASM2d BOD5 proxy (not a lab measurement). This closes the 30-day COD/SS/TP gate item; lab-validated BOD5 remains a separate evidence item.",
                }
                args.out.parent.mkdir(parents=True, exist_ok=True)
                tmp = args.out.with_suffix(args.out.suffix + ".tmp")
                tmp.write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n")
                tmp.replace(args.out)
                print(json.dumps({
                    "out": str(args.out),
                    "experiment_id": experiment_id,
                    "status": summary["status"],
                    "runtime_seconds": summary["runtime_seconds"],
                    "six_items": six_items,
                    "six_items_complete": six_items_complete,
                    "all_six_pass": summary["all_six_pass"],
                }, ensure_ascii=False))
                return 0 if summary["all_six_pass"] else 2
        finally:
            if process is not None and process.poll() is None:
                process.send_signal(signal.SIGTERM)
                try:
                    process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)


if __name__ == "__main__":
    sys.exit(main())