#!/usr/bin/env python3
"""V2 rollback/recovery drill with machine-readable evidence.

The old TypeScript product has been removed; rollback now means recovering the
current Rust V2 service from its own consistent SQLite backup, not starting a
legacy V1 server. The drill runs on loopback with a temporary database:

  1. start the V2 release server, verify health/OpenAPI, submit a small ASM1
     experiment and wait for it to succeed;
  2. stop the server (SIGTERM), prove the port closed, and create a consistent
     backup with the V2 `backup` CLI;
  3. remove the working database, restore from the backup, restart the server
     and prove the original experiment is still readable with the same status;
  4. stop again and prove the port closed.

The resulting JSON is consumed by `scripts/cutover_gate_v3.py` item
`rollback_drill`. A passing drill proves recoverability only; production
Cutover still requires every capability and site gate. SIGTERM must produce a
graceful exit code 0; a signal-killed (-15) process fails the stop check.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "rust-v2" / "fixtures" / "bsm1-official.json"


def http_json(method: str, url: str, body: dict | None = None, timeout: float = 10.0):
    data = None
    headers = {"Accept": "application/json"}
    if body is not None:
        data = json.dumps(body).encode("utf-8")
        headers["Content-Type"] = "application/json"
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            raw = response.read()
            return response.status, json.loads(raw) if raw else {}
    except urllib.error.HTTPError as error:
        raw = error.read()
        try:
            payload = json.loads(raw) if raw else {}
        except json.JSONDecodeError:
            payload = {"raw": raw.decode("utf-8", "replace")[:500]}
        return error.code, payload
    except Exception as error:  # noqa: BLE001 - evidence records failures
        return 0, {"error": str(error)}


def wait_health(base: str, process: subprocess.Popen, timeout: float = 30.0):
    deadline = time.monotonic() + timeout
    last = {"error": "not probed"}
    while time.monotonic() < deadline:
        if process.poll() is not None:
            return 0, {"error": f"process exited early with code {process.returncode}"}
        status, body = http_json("GET", f"{base}/api/health", timeout=2.0)
        if status == 200:
            return status, body
        last = body
        time.sleep(0.25)
    return 0, last


def wait_experiment(base: str, experiment_id: str, process: subprocess.Popen, timeout: float = 90.0):
    deadline = time.monotonic() + timeout
    last = {"error": "not polled"}
    while time.monotonic() < deadline:
        if process.poll() is not None:
            return 0, {"error": f"process exited early with code {process.returncode}"}
        status, body = http_json("GET", f"{base}/api/v1/experiments/{experiment_id}", timeout=5.0)
        last = body
        if status == 200 and body.get("status") in {"succeeded", "failed", "cancelled"}:
            return status, body
        time.sleep(0.25)
    return 0, last


def stop_process(process: subprocess.Popen, timeout: float = 10.0):
    if process.poll() is None:
        process.send_signal(signal.SIGTERM)
        try:
            process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
    return process.returncode


def port_closed(host: str, port: int) -> bool:
    try:
        with socket.create_connection((host, port), timeout=0.5):
            return False
    except OSError:
        return True


def start_server(binary: Path, db: Path, port: int, log_path: Path):
    log_handle = log_path.open("ab")
    process = subprocess.Popen(
        [
            str(binary),
            "serve",
            "--bind",
            f"127.0.0.1:{port}",
            "--db",
            str(db),
            "--queue-capacity",
            "4",
        ],
        cwd=str(ROOT),
        stdout=log_handle,
        stderr=subprocess.STDOUT,
        env={**os.environ, "RUST_LOG": "info"},
        start_new_session=True,
    )
    return process, log_handle


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--v2-bin",
        type=Path,
        default=ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2",
    )
    parser.add_argument("--port", type=int, default=5326)
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "docs" / "cutover" / "rollback-drill-v0.2.28.json",
    )
    args = parser.parse_args()

    result = {
        "schema": "aquapilot.cutover.rollback_drill.v2",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "passed": False,
        "v2_stop_verified": False,
        "backup_restore_verified": False,
        "data_preserved": False,
        "checks": {},
        "notes": [],
    }
    if not args.v2_bin.exists():
        result["notes"].append(f"V2 binary missing: {args.v2_bin}")
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
        print(json.dumps(result, ensure_ascii=False))
        return 1

    fixture = json.loads(FIXTURE.read_text())
    base = f"http://127.0.0.1:{args.port}"
    with tempfile.TemporaryDirectory(prefix="aquapilot-rollback-drill-") as temp_dir:
        temp = Path(temp_dir)
        db = temp / "v2.sqlite"
        backup = temp / "v2-backup.sqlite"
        log = temp / "v2-server.log"

        # Phase 1: run a real experiment to have durable state worth recovering.
        process, log_handle = start_server(args.v2_bin, db, args.port, log)
        try:
            health_status, health = wait_health(base, process)
            openapi_status, openapi = http_json("GET", f"{base}/api/openapi.json", timeout=5.0)
            submit_status, submitted = http_json(
                "POST",
                f"{base}/api/v1/experiments",
                {
                    "name": "rollback-drill",
                    "model": "asm1",
                    "config": fixture,
                    "duration_min": 30.0,
                    "dt_min": 1.0,
                    "sample_every_min": 15.0,
                },
                timeout=10.0,
            )
            experiment_id = submitted.get("id") if isinstance(submitted, dict) else None
            detail_status = 0
            detail: dict = {"error": "not polled"}
            if isinstance(experiment_id, str) and experiment_id:
                detail_status, detail = wait_experiment(base, experiment_id, process)
            result["checks"]["phase1"] = {
                "health_status": health_status,
                "health_version": health.get("version") if isinstance(health, dict) else None,
                "openapi_status": openapi_status,
                "openapi_version": openapi.get("openapi") if isinstance(openapi, dict) else None,
                "submit_status": submit_status,
                "experiment_id": experiment_id,
                "detail_status": detail_status,
                "experiment_status": detail.get("status") if isinstance(detail, dict) else None,
            }
        finally:
            exit_code = stop_process(process)
            log_handle.close()
            closed = port_closed("127.0.0.1", args.port)
            result["checks"]["phase1"].update(
                {"exit_code": exit_code, "port_closed_after_stop": closed}
            )

        # Phase 2: consistent SQLite backup via the V2 CLI.
        backup_proc = subprocess.run(
            [str(args.v2_bin), "backup", "--db", str(db), "--out", str(backup)],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
        backup_ok = backup_proc.returncode == 0 and backup.exists() and backup.stat().st_size > 0
        result["checks"]["backup"] = {
            "exit_code": backup_proc.returncode,
            "stdout": backup_proc.stdout.strip()[-500:],
            "stderr": backup_proc.stderr.strip()[-500:],
            "exists": backup.exists(),
            "bytes": backup.stat().st_size if backup.exists() else 0,
        }

        # Phase 3: remove the working DB, restore from backup, restart, re-read.
        for suffix in ("", "-wal", "-shm"):
            path = Path(str(db) + suffix)
            if path.exists():
                path.unlink()
        if backup_ok:
            backup.replace(db)
        process2, log_handle2 = start_server(args.v2_bin, db, args.port, log)
        try:
            health2_status, health2 = wait_health(base, process2)
            openapi2_status, openapi2 = http_json("GET", f"{base}/api/openapi.json", timeout=5.0)
            restored_detail_status = 0
            restored_detail: dict = {"error": "no experiment id"}
            if isinstance(experiment_id, str) and experiment_id:
                restored_detail_status, restored_detail = http_json(
                    "GET",
                    f"{base}/api/v1/experiments/{experiment_id}",
                    timeout=5.0,
                )
            result["checks"]["phase2"] = {
                "health_status": health2_status,
                "health_version": health2.get("version") if isinstance(health2, dict) else None,
                "openapi_status": openapi2_status,
                "openapi_version": openapi2.get("openapi") if isinstance(openapi2, dict) else None,
                "restored_detail_status": restored_detail_status,
                "restored_experiment_status": restored_detail.get("status")
                if isinstance(restored_detail, dict)
                else None,
                "restored_experiment_id": restored_detail.get("id")
                if isinstance(restored_detail, dict)
                else None,
            }
        finally:
            exit2 = stop_process(process2)
            log_handle2.close()
            closed2 = port_closed("127.0.0.1", args.port)
            result["checks"]["phase2"].update(
                {"exit_code": exit2, "port_closed_after_stop": closed2}
            )
        result["checks"]["log_tail"] = log.read_text(errors="replace")[-1200:]

        phase1 = result["checks"]["phase1"]
        phase2 = result["checks"].get("phase2", {})
        phase1_ok = (
            phase1.get("health_status") == 200
            and phase1.get("openapi_status") == 200
            and phase1.get("submit_status") in (200, 202)
            and phase1.get("detail_status") == 200
            and phase1.get("experiment_status") == "succeeded"
        )
        phase2_ok = (
            phase2.get("health_status") == 200
            and phase2.get("openapi_status") == 200
            and phase2.get("restored_detail_status") == 200
            and phase2.get("restored_experiment_status") == "succeeded"
            and phase2.get("restored_experiment_id") == experiment_id
        )
        phase1_stopped = bool(
            phase1.get("port_closed_after_stop") is True
            and phase1.get("exit_code") == 0
        )
        phase2_stopped = bool(
            phase2.get("port_closed_after_stop") is True
            and phase2.get("exit_code") == 0
        )
        result["v2_stop_verified"] = phase1_stopped and phase2_stopped
        result["backup_restore_verified"] = bool(backup_ok and phase1_ok and phase2_ok)
        result["data_preserved"] = bool(
            phase1_ok
            and phase2_ok
            and isinstance(experiment_id, str)
            and phase2.get("restored_experiment_id") == experiment_id
        )
        result["passed"] = bool(
            result["v2_stop_verified"]
            and result["backup_restore_verified"]
            and result["data_preserved"]
        )
        result["notes"] = [
            "V2-only rollback drill: real ASM1 experiment -> graceful SIGTERM exit 0 -> consistent SQLite backup -> working DB removed -> backup restored -> restart -> experiment readable as succeeded -> graceful SIGTERM exit 0.",
            "A passing drill proves recoverability only; production Cutover remains NO-GO until every developer and site-owned gate passes.",
        ]

    args.out.parent.mkdir(parents=True, exist_ok=True)
    tmp = args.out.with_name(args.out.name + ".tmp")
    tmp.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(args.out)
    print(
        json.dumps(
            {
                "out": str(args.out),
                "passed": result["passed"],
                "v2_stop_verified": result["v2_stop_verified"],
                "backup_restore_verified": result["backup_restore_verified"],
                "data_preserved": result["data_preserved"],
            },
            ensure_ascii=False,
        )
    )
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())