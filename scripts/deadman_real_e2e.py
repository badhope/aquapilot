#!/usr/bin/env python3
"""Real wall-clock dead-man watchdog E2E against a running V2 release server.

Unlike unit tests that inject `now`, this starts the server with a 1 s watchdog
poll and a 2 s dead-man timeout, sets policy auto_with_guardrails through the
API, then writes a stale armed heartbeat row directly to SQLite (simulating an
AI loop that armed and then hung without any further touch). The independent
background thread must latch emergency_stop, write the audit record with actor
`field-watchdog`, and disarm the heartbeat within a few seconds.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def request_json(method: str, url: str, payload: dict | None = None, timeout: float = 10.0):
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
            return 0, {"error": f"process exited early code {process.returncode}"}
        status, body = request_json("GET", f"{base}/api/health", timeout=2.0)
        if status == 200:
            return status, body
        time.sleep(0.2)
    return 0, {"error": "health timeout"}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--v2-bin",
        type=Path,
        default=ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2",
    )
    parser.add_argument("--port", type=int, default=5328)
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "docs" / "cutover" / "deadman-real-thread-v0.2.2.json",
    )
    args = parser.parse_args()

    generated_at = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    result: dict = {
        "schema": "aquapilot.field.deadman_real_thread.v1",
        "generated_at": generated_at,
        "passed": False,
        "note": (
            "Real server process + independent background watchdog thread + wall-clock timeout: "
            "policy auto_with_guardrails, stale armed heartbeat seeded directly in SQLite to "
            "simulate a hung AI loop, 2 s timeout / 1 s poll; emergency stop must latch and audit."
        ),
        "checks": {},
    }
    base = f"http://127.0.0.1:{args.port}"
    process = None
    with tempfile.TemporaryDirectory(prefix="aquapilot-deadman-e2e-") as temp_dir:
        temp = Path(temp_dir)
        db_path = temp / "deadman.sqlite"
        log_path = temp / "v2.log"
        env = {
            **os.environ,
            "AQUAPILOT_FIELD_DEADMAN_SECONDS": "2",
            "AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS": "1",
            "RUST_LOG": "info",
        }
        try:
            with log_path.open("wb") as log_handle:
                process = subprocess.Popen(
                    [
                        str(args.v2_bin), "serve",
                        "--bind", f"127.0.0.1:{args.port}",
                        "--db", str(db_path),
                        "--queue-capacity", "4",
                    ],
                    cwd=str(ROOT),
                    stdout=log_handle,
                    stderr=subprocess.STDOUT,
                    env=env,
                    start_new_session=True,
                )
                health_status, health = wait_health(base, process)
                result["checks"]["health"] = {"status": health_status, "body": health}

                policy_status, policy_body = request_json(
                    "POST",
                    f"{base}/api/v1/automation/field-control",
                    {
                        "action": "set_policy",
                        "policy": "auto_with_guardrails",
                        "reason": "v0.2.2 real dead-man thread E2E",
                    },
                )
                result["checks"]["set_policy"] = {
                    "status": policy_status,
                    "policy": policy_body.get("policy") if isinstance(policy_body, dict) else None,
                    "audit_seq": policy_body.get("audit_seq") if isinstance(policy_body, dict) else None,
                }

                now = int(time.time())
                stale_last_beat = now - 30
                conn = sqlite3.connect(str(db_path), timeout=5.0)
                conn.execute(
                    "UPDATE field_heartbeat SET armed=1, decision_cycle_id=?, last_beat_at=?, "
                    "timeout_seconds=2, updated_at=? WHERE id=1",
                    ("dc-deadman-real-thread-e2e", stale_last_beat, now),
                )
                conn.commit()
                seeded = {
                    "armed": True,
                    "decision_cycle_id": "dc-deadman-real-thread-e2e",
                    "last_beat_at": stale_last_beat,
                    "timeout_seconds": 2,
                    "seeded_at_unix": now,
                    "age_at_seed_seconds": now - stale_last_beat,
                }
                conn.close()
                result["checks"]["seeded_heartbeat"] = seeded

                # Watchdog polls every 1 s; give it up to 12 s to latch.
                deadline = time.monotonic() + 12.0
                state_body = {}
                state_status = 0
                elapsed = 0.0
                latched_at = None
                while time.monotonic() < deadline:
                    time.sleep(0.25)
                    state_status, state_body = request_json(
                        "GET", f"{base}/api/v1/automation/field-state", timeout=5.0
                    )
                    if isinstance(state_body, dict) and state_body.get("emergency_stop") is True:
                        latched_at = time.time()
                        elapsed = time.monotonic() - (deadline - 12.0)
                        break
                result["checks"]["field_state"] = {"status": state_status, "body": state_body}
                result["checks"]["latch_observed"] = latched_at is not None
                result["checks"]["latch_observed_after_seconds"] = round(elapsed, 2)

                conn = sqlite3.connect(str(db_path), timeout=5.0)
                conn.row_factory = sqlite3.Row
                audits = [
                    dict(row)
                    for row in conn.execute(
                        "SELECT seq, action, actor, target, reason, created_at FROM audit_log "
                        "ORDER BY seq DESC LIMIT 20"
                    ).fetchall()
                ]
                heartbeat = dict(
                    conn.execute(
                        "SELECT armed, decision_cycle_id, last_beat_at, timeout_seconds, updated_at "
                        "FROM field_heartbeat WHERE id=1"
                    ).fetchone()
                )
                conn.close()
                result["checks"]["heartbeat_after"] = heartbeat
                result["checks"]["audit_records"] = audits
                watchdog_audits = [
                    record
                    for record in audits
                    if record.get("action") == "field.emergency_stop"
                    and record.get("actor") == "field-watchdog"
                    and record.get("target") == "field-safety"
                ]
                result["checks"]["watchdog_emergency_audit_found"] = bool(watchdog_audits)
                deadman = (state_body or {}).get("deadman") or {}
                reason_text = str(state_body.get("reason", "")) + " " + str(deadman.get("note", ""))
                result["passed"] = bool(
                    health_status == 200
                    and policy_status == 200
                    and latched_at is not None
                    and state_body.get("emergency_stop") is True
                    and "deadman_watchdog_stale_heartbeat" in reason_text
                    and "dc-deadman-real-thread-e2e" in reason_text
                    and heartbeat.get("armed") == 0
                    and bool(watchdog_audits)
                )
        finally:
            if process is not None and process.poll() is None:
                process.send_signal(signal.SIGTERM)
                try:
                    process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)
            result["checks"]["exit_code"] = process.returncode if process is not None else None
            result["checks"]["v2_log_tail"] = log_path.read_text(errors="replace")[-1200:]

    args.out.parent.mkdir(parents=True, exist_ok=True)
    tmp = args.out.with_suffix(args.out.suffix + ".tmp")
    tmp.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(args.out)
    print(json.dumps({
        "out": str(args.out),
        "passed": result["passed"],
        "latch_observed": result["checks"].get("latch_observed"),
        "latch_observed_after_seconds": result["checks"].get("latch_observed_after_seconds"),
        "watchdog_emergency_audit_found": result["checks"].get("watchdog_emergency_audit_found"),
        "heartbeat_after_armed": result["checks"].get("heartbeat_after", {}).get("armed"),
    }, ensure_ascii=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())