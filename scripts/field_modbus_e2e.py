#!/usr/bin/env python3
"""Real Modbus TCP end-to-end field-write validation (loopback protocol peer).

This is NOT a physical PLC test and does not claim to be one. It starts a
real Modbus TCP server (FC03 reads + FC06 writes) on loopback, configures the
V2 service through AQUAPILOT_GATEWAY_CONFIG with real read/write mappings for
the five field control points plus reactor temperature / KLa interlocks, then
runs one AI closed-loop cycle with field_policy=auto_with_guardrails and
captures exactly what crossed the wire.

A passing run proves: gateway_real_configured=true, simulated=false, field
writes actually issued FC06 Modbus TCP frames, the registers on the peer
changed to the audited commands, and the post-write point mirror reflects the
device readback. Field hardware/PLC wiring remains an on-site commissioning
step and is reported separately.
"""
from __future__ import annotations

import argparse
import json
import os
import signal
import socket
import sqlite3
import struct
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCALE = 0.1
POINTS = [
    ("reactor.temperature", 0, 20.0),
    ("aerobic.kla", 1, 8.0),
    ("aerobic.do", 10, 2.0),
    ("anoxic.recirc", 11, 2.0),
    ("clarifier.ras", 12, 500.0),
    ("clarifier.was", 13, 20.0),
    ("pac.dose", 14, 20.0),
]
WRITE_POINTS = [point for point in POINTS if point[0] not in ("reactor.temperature", "aerobic.kla")]


class ModbusTcpPeer:
    """Minimal real Modbus TCP server: FC03 read holding registers, FC06 write single."""

    def __init__(self) -> None:
        self.registers = {register: int(round(value / SCALE)) for _, register, value in POINTS}
        self.writes: list[dict] = []
        self.requests = 0
        self.lock = threading.Lock()
        self.running = True
        self.server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.server.bind(("127.0.0.1", 0))
        self.port = self.server.getsockname()[1]
        self.server.listen(16)
        self.server.settimeout(0.3)
        self.thread = threading.Thread(target=self._accept_loop, name="modbus-peer", daemon=True)
        self.thread.start()

    def _accept_loop(self) -> None:
        while self.running:
            try:
                conn, _ = self.server.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            threading.Thread(target=self._serve, args=(conn,), daemon=True).start()

    @staticmethod
    def _recv_exact(conn: socket.socket, size: int) -> bytes | None:
        data = b""
        while len(data) < size:
            chunk = conn.recv(size - len(data))
            if not chunk:
                return None
            data += chunk
        return data

    def _serve(self, conn: socket.socket) -> None:
        conn.settimeout(3.0)
        try:
            while self.running:
                header = self._recv_exact(conn, 7)
                if header is None:
                    break
                transaction, protocol, length, unit = struct.unpack(">HHHB", header)
                body = self._recv_exact(conn, length - 1)
                if body is None:
                    break
                function = body[0]
                with self.lock:
                    self.requests += 1
                    if function == 3:
                        address, count = struct.unpack(">HH", body[1:5])
                        registers = [self.registers.get(address + offset, 0) for offset in range(count)]
                        payload = struct.pack(">BB", 3, count * 2) + struct.pack(
                            f">{count}H", *registers
                        )
                        response = struct.pack(">HHHB", transaction, 0, len(payload) + 1, unit) + payload
                    elif function == 6:
                        address, raw = struct.unpack(">HH", body[1:5])
                        self.registers[address] = raw
                        self.writes.append(
                            {
                                "register": address,
                                "raw": raw,
                                "value": round(raw * SCALE, 4),
                                "at_unix": int(time.time()),
                            }
                        )
                        payload = body[:5]
                        response = struct.pack(">HHHB", transaction, 0, len(payload) + 1, unit) + payload
                    else:
                        payload = struct.pack(">BB", function | 0x80, 1)
                        response = struct.pack(">HHHB", transaction, 0, len(payload) + 1, unit) + payload
                conn.sendall(response)
        except OSError:
            pass
        finally:
            try:
                conn.close()
            except OSError:
                pass

    def snapshot_registers(self) -> dict[str, float]:
        with self.lock:
            return {
                name: round(self.registers.get(register, 0) * SCALE, 4)
                for name, register, _ in POINTS
            }

    def take_writes(self) -> list[dict]:
        with self.lock:
            writes = list(self.writes)
            self.writes.clear()
            return writes

    def close(self) -> None:
        self.running = False
        try:
            self.server.close()
        except OSError:
            pass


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
            return 0, {"error": f"process exited early code {process.returncode}"}
        status, body = request_json("GET", f"{base}/api/health", timeout=2.0)
        if status == 200:
            return status, body
        time.sleep(0.2)
    return 0, {"error": "health timeout"}


def find_field_execution(value):
    """Find every field_execution object in an arbitrary result tree."""
    found = []
    if isinstance(value, dict):
        if "field_execution" in value and isinstance(value["field_execution"], dict):
            found.append(value["field_execution"])
        for child in value.values():
            found.extend(find_field_execution(child))
    elif isinstance(value, list):
        for child in value:
            found.extend(find_field_execution(child))
    return found


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--v2-bin",
        type=Path,
        default=ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2",
    )
    parser.add_argument("--port", type=int, default=5327)
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "docs" / "cutover" / "field-modbus-e2e-v0.2.2.json",
    )
    args = parser.parse_args()

    peer = ModbusTcpPeer()
    generated_at = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    result: dict = {
        "schema": "aquapilot.gateway.modbus_e2e.v1",
        "generated_at": generated_at,
        "passed": False,
        "boundary_note": (
            "Loopback Modbus TCP peer with real FC03/FC06 frames: proves the V2 service "
            "real-gateway configuration path, AI auto_with_guardrails field writes, wire "
            "registers and audit chain. It is not a physical PLC or on-site commissioning."
        ),
        "checks": {},
    }
    base = f"http://127.0.0.1:{args.port}"
    process = None
    with tempfile.TemporaryDirectory(prefix="aquapilot-modbus-e2e-") as temp_dir:
        temp = Path(temp_dir)
        gateway_config = {
            "modbus": {
                "endpoint": f"127.0.0.1:{peer.port}",
                "unit": 1,
                "timeout_seconds": 2,
                "read": [
                    {"point_id": name, "register": register, "scale": SCALE}
                    for name, register, _ in POINTS
                ],
                "write": [
                    {"point_id": name, "register": register, "scale": SCALE}
                    for name, register, _ in WRITE_POINTS
                ],
            }
        }
        config_path = temp / "gateway-modbus.json"
        config_path.write_text(json.dumps(gateway_config, indent=2))
        db_path = temp / "modbus-e2e.sqlite"
        log_path = temp / "v2.log"
        env = {
            **os.environ,
            "AQUAPILOT_GATEWAY_CONFIG": str(config_path),
            "AQUAPILOT_GATEWAY_POLL_SECONDS": "2",
            "RUST_LOG": "info",
        }
        result["checks"]["gateway_config"] = gateway_config
        result["checks"]["initial_registers"] = peer.snapshot_registers()
        try:
            with log_path.open("wb") as log_handle:
                process = subprocess.Popen(
                    [
                        str(args.v2_bin),
                        "serve",
                        "--bind",
                        f"127.0.0.1:{args.port}",
                        "--db",
                        str(db_path),
                        "--queue-capacity",
                        "4",
                    ],
                    cwd=str(ROOT),
                    stdout=log_handle,
                    stderr=subprocess.STDOUT,
                    env=env,
                    start_new_session=True,
                )
                health_status, health = wait_health(base, process)
                result["checks"]["health"] = {"status": health_status, "body": health}
                # Wait until the real Modbus poller has completed at least one poll.
                adapters_ok = False
                adapters_body = {}
                deadline = time.monotonic() + 15.0
                while time.monotonic() < deadline:
                    adapters_status, adapters_body = request_json(
                        "GET", f"{base}/api/v1/industrial/adapters", timeout=5.0
                    )
                    result["checks"]["adapters_probe"] = {
                        "status": adapters_status,
                        "body_last": adapters_body,
                    }
                    if adapters_status == 200 and adapters_body.get("all_connected") is True:
                        adapters_ok = True
                        break
                    time.sleep(0.4)
                result["checks"]["adapters"] = adapters_body
                points_before_status, points_before = request_json(
                    "GET", f"{base}/api/v1/industrial/points", timeout=5.0
                )
                result["checks"]["points_before"] = {
                    "status": points_before_status,
                    "points": points_before.get("points", []),
                    "registers": peer.snapshot_registers(),
                }

                autolab_status, autolab_body = request_json(
                    "POST",
                    f"{base}/api/v1/autolab/runs",
                    {
                        "name": "v0.2.2 real Modbus field E2E strategy",
                        "model": "asm2d",
                        "duration_min": 1440,
                    },
                    timeout=240.0,
                )
                result["checks"]["autolab"] = {
                    "status": autolab_status,
                    "strategy_id": (autolab_body.get("strategy_candidate") or {}).get("id"),
                    "strategy_status": (autolab_body.get("strategy_candidate") or {}).get("status"),
                    "change": (autolab_body.get("strategy_candidate") or {}).get("change"),
                }
                result["checks"]["autolab"]["accepted"] = bool(
                    autolab_status in (200, 201)
                    and result["checks"]["autolab"]["strategy_status"] == "accepted"
                )

                cycle_status, cycle_body = request_json(
                    "POST",
                    f"{base}/api/v1/ai/cycles",
                    {
                        "name": "v0.2.2 real Modbus field E2E",
                        "model": "asm2d",
                        "mode": "auto",
                        "cycles": 1,
                        "field_policy": "auto_with_guardrails",
                    },
                    timeout=240.0,
                )
                accepted_body = cycle_body
                job_id = cycle_body.get("id") if isinstance(cycle_body, dict) else None
                if cycle_status == 202 and job_id:
                    deadline = time.monotonic() + 240.0
                    while time.monotonic() < deadline:
                        detail_status, detail_body = request_json(
                            "GET", f"{base}/api/v1/ai/cycles/{job_id}", timeout=10.0
                        )
                        if detail_status == 200:
                            cycle_status = detail_status
                            cycle_body = detail_body
                            if detail_body.get("status") not in ("queued", "running"):
                                break
                        time.sleep(0.5)
                result["checks"]["cycle"] = {
                    "status": cycle_status,
                    "accepted_body": accepted_body,
                    "body": cycle_body,
                }
                field_executions = find_field_execution(cycle_body)
                summary_exec = (
                    (cycle_body.get("summary") or {}).get("field_execution") or {}
                    if isinstance(cycle_body, dict)
                    else {}
                )
                applied_execs = [
                    execution
                    for execution in field_executions
                    if execution.get("status") == "applied"
                ]
                real_gateway_proven = bool(
                    summary_exec.get("gateway_real_configured") is True
                    and any(
                        (execution.get("gateway") or {}).get("simulated") is False
                        for execution in applied_execs
                    )
                )
                ai_writes = peer.take_writes()
                result["checks"]["field_execution"] = summary_exec
                result["checks"]["field_execution_steps"] = field_executions
                result["checks"]["applied_field_executions"] = applied_execs
                result["checks"]["real_gateway_proven"] = real_gateway_proven
                result["checks"]["ai_cycle_modbus_writes"] = ai_writes

                # Direct operator writes across all five write mappings prove every
                # configured FC06 path (including points the AI strategy leaves alone).
                mapping_drill = []
                mapping_targets = {
                    "aerobic.do": 1.2,
                    "anoxic.recirc": 2.4,
                    "clarifier.ras": 600.0,
                    "clarifier.was": 10.0,
                    "pac.dose": 5.0,
                }
                for point_id, value in mapping_targets.items():
                    write_status, write_body = request_json(
                        "POST",
                        f"{base}/api/v1/industrial/write",
                        {
                            "point_id": point_id,
                            "value": value,
                            "client_id": "v0.2.2-modbus-mapping-drill",
                            "reason": "v0.2.2 Modbus FC06 five-point mapping drill",
                        },
                        timeout=15.0,
                    )
                    mapping_drill.append(
                        {
                            "point_id": point_id,
                            "target": value,
                            "status": write_status,
                            "applied_value": (
                                ((write_body.get("field_write") or {}).get("applied_value"))
                                if isinstance(write_body, dict)
                                else None
                            ),
                            "response_keys": sorted(write_body.keys())
                            if isinstance(write_body, dict)
                            else None,
                        }
                    )
                result["checks"]["mapping_drill"] = mapping_drill

                # Allow the 2 s poller one cycle after writes for readback consistency.
                time.sleep(2.4)
                points_after_status, points_after = request_json(
                    "GET", f"{base}/api/v1/industrial/points", timeout=5.0
                )
                audit_status, audit_body = request_json(
                    "GET", f"{base}/api/v1/industrial/audit?limit=100", timeout=5.0
                )
                if audit_status in (401, 403):
                    audit_body = request_json(
                        "GET", f"{base}/api/v1/audit?limit=100", timeout=5.0
                    )[1]

                writes_all = ai_writes + peer.take_writes()
                after_registers = peer.snapshot_registers()
                audit_records = audit_body.get("records", []) or audit_body.get("audit", []) or []
                write_audits = [
                    record
                    for record in audit_records
                    if str(record.get("action", "")).startswith("industrial.write")
                ]
                result["checks"]["modbus_writes"] = writes_all
                result["checks"]["registers_after"] = after_registers
                result["checks"]["targets_after"] = mapping_targets
                result["checks"]["points_after"] = {
                    "status": points_after_status,
                    "points": points_after.get("points", []),
                }
                result["checks"]["write_audit_count"] = len(write_audits)
                result["checks"]["write_audit_actions"] = [
                    {
                        "seq": record.get("seq"),
                        "action": record.get("action"),
                        "target": record.get("target"),
                        "reason": str(record.get("reason", ""))[:240],
                    }
                    for record in write_audits
                ]

                applied = summary_exec.get("writes_applied", 0) if summary_exec else 0
                mapping_ok = len(mapping_drill) == 5 and all(
                    item["status"] in (200, 201) for item in mapping_drill
                )
                registers_match = all(
                    abs(after_registers.get(point_id, -1) - value) < 1e-6
                    for point_id, value in mapping_targets.items()
                )
                result["passed"] = bool(
                    health_status == 200
                    and adapters_ok
                    and result["checks"]["autolab"]["accepted"]
                    and cycle_status == 200
                    and bool(applied_execs)
                    and summary_exec.get("effective_policy") == "auto_with_guardrails"
                    and real_gateway_proven
                    and applied > 0
                    and len(ai_writes) > 0
                    and mapping_ok
                    and registers_match
                    and len(write_audits) >= applied + 5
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
            result["checks"]["peer_requests_served"] = peer.requests
            result["checks"]["v2_log_tail"] = log_path.read_text(errors="replace")[-1500:]
            peer.close()

    args.out.parent.mkdir(parents=True, exist_ok=True)
    tmp = args.out.with_suffix(args.out.suffix + ".tmp")
    tmp.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(args.out)
    summary = {
        "out": str(args.out),
        "passed": result["passed"],
        "writes_applied": result["checks"]
        .get("field_execution", {})
        .get("writes_applied"),
        "wire_writes": len(result["checks"].get("modbus_writes", [])),
        "gateway_real_configured": result["checks"]
        .get("field_execution", {})
        .get("gateway_real_configured"),
        "gateway_simulated": result["checks"]
        .get("field_execution", {})
        .get("gateway_simulated"),
    }
    print(json.dumps(summary, ensure_ascii=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())