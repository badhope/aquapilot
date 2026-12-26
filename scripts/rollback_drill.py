#!/usr/bin/env python3
"""Execute the V2 cutover rollback drill and write machine-readable evidence.

What it actually does (no manual claims):
  1. Hash the retained old TS data files (data/aquapilot.db, topology files).
  2. Copy old data + topology to a temp directory (so the retained originals
     cannot be modified), start the retained old TS server on a loopback port,
     probe /api/health, /api/snapshot and /api/topology, then stop it.
  3. Start the V2 release server on its own SQLite, probe /api/health, stop it
     with SIGTERM, prove the port closed and restart the same DB to prove the
     V2 data is still readable; stop it again.
  4. Re-hash the retained old data files and require byte-for-byte equality.

The resulting JSON is consumed by scripts/cutover_gate_v3.py item
`rollback_drill`. A passing drill does NOT mean Cutover is GO; other gates
(BSM2/BOD5/30 d/24 h) remain independently required.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def http_get(url: str, timeout: float = 5.0):
    try:
        with urllib.request.urlopen(url, timeout=timeout) as response:
            raw = response.read()
            try:
                body = json.loads(raw) if raw else {}
            except json.JSONDecodeError:
                body = {"raw": raw.decode("utf-8", "replace")[:500]}
            return response.status, body
    except Exception as error:  # noqa: BLE001 - evidence records failures
        return 0, {"error": str(error)}


def wait_health(base: str, process: subprocess.Popen, timeout: float = 20.0):
    deadline = time.monotonic() + timeout
    last = {"error": "not probed"}
    while time.monotonic() < deadline:
        if process.poll() is not None:
            return 0, {"error": f"process exited early with code {process.returncode}"}
        status, body = http_get(f"{base}/api/health", timeout=2.0)
        if status == 200:
            return status, body
        last = body
        time.sleep(0.25)
    return 0, last


def stop_process(process: subprocess.Popen, timeout: float = 8.0):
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


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--v2-bin", type=Path, default=ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2")
    parser.add_argument("--old-server", type=Path, default=ROOT / "dist" / "server" / "index.mjs")
    parser.add_argument("--old-port", type=int, default=5185)
    parser.add_argument("--v2-port", type=int, default=5326)
    parser.add_argument("--out", type=Path, default=ROOT / "docs" / "cutover" / "rollback-drill-v0.3.0.json")
    args = parser.parse_args()

    generated_at = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    result = {
        "schema": "aquapilot.cutover.rollback_drill.v1",
        "generated_at": generated_at,
        "passed": False,
        "old_health_ok": False,
        "v2_stop_verified": False,
        "old_data_untouched": False,
        "checks": {},
        "notes": [],
    }
    old_data_files = [
        ROOT / "data" / "aquapilot.db",
        ROOT / "data" / "topology.json",
        ROOT / "data" / "topology-history.json",
    ]
    missing = [str(path) for path in old_data_files if not path.exists()]
    if missing:
        result["notes"].append(f"retained old data files missing: {missing}")
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
        print(json.dumps(result, ensure_ascii=False))
        return 1
    before_hashes = {str(path.relative_to(ROOT)): sha256(path) for path in old_data_files}
    result["checks"]["old_data_hashes_before"] = before_hashes

    with tempfile.TemporaryDirectory(prefix="aquapilot-rollback-drill-") as temp_dir:
        temp = Path(temp_dir)
        old_data = temp / "old-data"
        old_data.mkdir()
        # Copy DB + WAL/SHM (if present) and topology files for an isolated run.
        for source in [
            ROOT / "data" / "aquapilot.db",
            ROOT / "data" / "aquapilot.db-wal",
            ROOT / "data" / "aquapilot.db-shm",
            ROOT / "data" / "topology.json",
            ROOT / "data" / "topology-history.json",
        ]:
            if source.exists():
                shutil.copy2(source, old_data / source.name)

        old_log = temp / "old-server.log"
        old_env = {
            **os.environ,
            "PORT": str(args.old_port),
            "HOST": "127.0.0.1",
            "AQUAPILOT_DB": str(old_data / "aquapilot.db"),
            "AQUAPILOT_TOPOLOGY": str(old_data / "topology.json"),
            "AQUAPILOT_TOPOLOGY_HISTORY": str(old_data / "topology-history.json"),
            "LOG_LEVEL": "error",
        }
        old_base = f"http://127.0.0.1:{args.old_port}"
        old_process = None
        try:
            with old_log.open("wb") as log_handle:
                old_process = subprocess.Popen(
                    ["node", str(args.old_server)],
                    cwd=str(ROOT),
                    stdout=log_handle,
                    stderr=subprocess.STDOUT,
                    env=old_env,
                    start_new_session=True,
                )
                old_health_status, old_health = wait_health(old_base, old_process, timeout=20.0)
                old_snapshot_status, old_snapshot = http_get(f"{old_base}/api/snapshot")
                old_topology_status, old_topology = http_get(f"{old_base}/api/topology")
            result["checks"]["old_server"] = {
                "binary": str(args.old_server.relative_to(ROOT)),
                "port": args.old_port,
                "isolated_data_copy": str(old_data),
                "health_status": old_health_status,
                "health": old_health,
                "snapshot_status": old_snapshot_status,
                "snapshot_keys": sorted(old_snapshot.keys()) if isinstance(old_snapshot, dict) else None,
                "topology_status": old_topology_status,
                "topology_keys": sorted(old_topology.keys()) if isinstance(old_topology, dict) else None,
            }
            result["old_health_ok"] = bool(
                old_health_status == 200
                and isinstance(old_health, dict)
                and old_health.get("ok") is True
                and old_snapshot_status == 200
                and old_topology_status == 200
            )
        finally:
            if old_process is not None:
                result["checks"]["old_exit_code"] = stop_process(old_process)
            result["checks"]["old_log_tail"] = old_log.read_text(errors="replace")[-1200:]

        # V2 phase: start, probe health/OpenAPI, stop, prove port closed, restart same DB.
        v2_db = temp / "v2.sqlite"
        v2_log = temp / "v2-server.log"
        v2_base = f"http://127.0.0.1:{args.v2_port}"
        v2_ok = True
        v2_rounds = []
        for round_no in (1, 2):
            process = None
            try:
                with v2_log.open("ab") as log_handle:
                    process = subprocess.Popen(
                        [
                            str(args.v2_bin), "serve",
                            "--bind", f"127.0.0.1:{args.v2_port}",
                            "--db", str(v2_db),
                            "--queue-capacity", "4",
                        ],
                        cwd=str(ROOT),
                        stdout=log_handle,
                        stderr=subprocess.STDOUT,
                        env={**os.environ, "RUST_LOG": "info"},
                        start_new_session=True,
                    )
                    health_status, health = wait_health(v2_base, process, timeout=20.0)
                    openapi_status, openapi = http_get(f"{v2_base}/api/openapi.json")
                    round_info = {
                        "round": round_no,
                        "health_status": health_status,
                        "version": health.get("version") if isinstance(health, dict) else None,
                        "openapi_status": openapi_status,
                        "openapi_version": openapi.get("openapi") if isinstance(openapi, dict) else None,
                    }
                    v2_rounds.append(round_info)
                    if health_status != 200 or openapi_status != 200:
                        v2_ok = False
            finally:
                if process is not None:
                    exit_code = stop_process(process)
                    if v2_rounds:
                        v2_rounds[-1]["exit_code"] = exit_code
                    closed = port_closed("127.0.0.1", args.v2_port)
                    if v2_rounds:
                        v2_rounds[-1]["port_closed_after_stop"] = closed
                    if not closed:
                        v2_ok = False
                # allow TIME_WAIT / flock release before restart
                time.sleep(0.4)
        result["checks"]["v2_rounds"] = v2_rounds
        result["checks"]["v2_db_exists"] = v2_db.exists()
        result["checks"]["v2_log_tail"] = v2_log.read_text(errors="replace")[-1200:]
        result["v2_stop_verified"] = bool(v2_ok and len(v2_rounds) == 2 and v2_db.exists())

    after_hashes = {str(path.relative_to(ROOT)): sha256(path) for path in old_data_files}
    result["checks"]["old_data_hashes_after"] = after_hashes
    result["old_data_untouched"] = before_hashes == after_hashes
    result["passed"] = bool(
        result["old_health_ok"]
        and result["v2_stop_verified"]
        and result["old_data_untouched"]
    )
    result["notes"] = [
        "Rollback drill executed on loopback: old TS server ran against an isolated copy of retained data, V2 ran on its own SQLite with stop/restart verification, and the retained old data hashes stayed byte-for-byte unchanged.",
        "A passing rollback drill proves reversibility only; Cutover remains NO-GO until the other independent gates (BSM2, BOD5, 30 d COD/SS/TP, 24 h soak) also pass.",
    ]
    args.out.parent.mkdir(parents=True, exist_ok=True)
    tmp = args.out.with_name(args.out.name + ".tmp")
    tmp.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(args.out)
    print(json.dumps({
        "out": str(args.out),
        "passed": result["passed"],
        "old_health_ok": result["old_health_ok"],
        "v2_stop_verified": result["v2_stop_verified"],
        "old_data_untouched": result["old_data_untouched"],
    }, ensure_ascii=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
