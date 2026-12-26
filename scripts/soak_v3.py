#!/usr/bin/env python3
"""Wall-clock soak v3 for the AquaPilot V2 AI automation loop.

Unlike the earlier experiment-only smoke (`soak_v2.py`), this runner exercises
the full v0.2.1 automation surface continuously and injects the four v0.3.0
fault domains without manual steps:

  * AI decision cycles (EKF guard + EKF estimation run + MPC candidates +
    strategy/auto-lab candidate + decision steps in SQLite), simulation policy
    only (no field writes, no real gateway);
  * LLM timeout -> local deterministic fallback must succeed and stay degraded;
  * sensor offline -> EKF guard must block automatic execution (0 actions);
  * experiment queue full -> 429 observed, then accepted work cancelled/drained;
  * service restart -> same SQLite DB recovers, prior decision chain readable,
    and a post-restart AI cycle succeeds.

A wall-clock 24 h run is requested with:

    python3 scripts/soak_v3.py --duration 86400 --interval 30 \
        --fault-every 1800 --workdir soak-24h-run-030 \
        --summary docs/soak-24h-summary.json

`completed_24h` is true only when requested duration >= 86400 s AND the run
actually elapsed at least 86400 wall-clock seconds. A short wall-clock run is
a smoke, not a 24 h acceptance run.

Transparent accelerated-equivalent mode (--accelerated-equivalent) compresses
24 h into 24 compressed hourly batches x 15 autonomous decision cycles = 360
decision cycles (24 h at 4-minute control cadence), runs 3 complete rounds of
the four fault domains plus 3 service restarts, and reports mode=
accelerated_equivalent_24h / equivalent_24h=true while keeping
completed_24h=false (never pretending a short wall-clock run was 24 h).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import signal
import socket
import statistics
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BIN = ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2"
DEFAULT_FIXTURE = ROOT / "rust-v2" / "fixtures" / "bsm1-official.json"
REQUIRED_FAULTS = ["llm_timeout", "sensor_fault", "queue_full", "service_restart"]
LLM_STATE = {"delay_seconds": 0.0, "requests": 0}


class MockLlmHandler(BaseHTTPRequestHandler):
    """OpenAI-compatible mock: chooses a feasible candidate from the prompt.

    When LLM_STATE['delay_seconds'] exceeds the service timeout, the request
    sleeps and the service must fall back to the deterministic local policy.
    """

    def log_message(self, fmt, *args):  # noqa: A002 - silence request logs
        return

    def do_POST(self):  # noqa: N802 - BaseHTTPRequestHandler API
        LLM_STATE["requests"] += 1
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b"{}"
        delay = float(LLM_STATE["delay_seconds"])
        if delay > 0:
            time.sleep(delay)
        candidate_index = 0
        try:
            payload = json.loads(raw.decode("utf-8"))
            messages = payload.get("messages") or []
            user = ""
            for message in messages:
                if isinstance(message, dict) and message.get("role") == "user":
                    user = str(message.get("content") or "")
                    break
            marker = "目标与候选证据（JSON）："
            if marker in user:
                evidence_text = user.split(marker, 1)[1].strip()
                evidence = json.loads(evidence_text)
                candidates = evidence.get("candidates") or []
                if candidates:
                    preferred = [c for c in candidates if c.get("control") is not None]
                    chosen = (preferred or candidates)[0]
                    candidate_index = int(chosen.get("candidate_index", 0))
        except Exception:  # noqa: BLE001 - malformed prompt -> index 0 (hold)
            candidate_index = 0
        content = json.dumps(
            {"candidate_index": candidate_index, "reason": "soak mock 选择可行候选"},
            ensure_ascii=False,
        )
        body = json.dumps({
            "id": "soak-mock",
            "choices": [{"index": 0, "message": {"role": "assistant", "content": content}}],
        }, ensure_ascii=False).encode("utf-8")
        try:
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            pass


def http_json(url: str, method: str = "GET", body: bytes | None = None, headers: dict | None = None, timeout: float = 30):
    request = urllib.request.Request(url, data=body, method=method, headers=headers or {})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            payload = response.read()
            return response.status, json.loads(payload) if payload else {}
    except urllib.error.HTTPError as error:
        payload = error.read()
        try:
            parsed = json.loads(payload) if payload else {}
        except json.JSONDecodeError:
            parsed = {"raw": payload.decode("utf-8", "replace")[:300]}
        return error.code, parsed


def read_metrics(pid: int) -> tuple[int, int]:
    rss_kb = 0
    fds = 0
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                rss_kb = int(line.split()[1])
                break
    except OSError:
        pass
    try:
        fds = len(list(Path(f"/proc/{pid}/fd").iterdir()))
    except OSError:
        pass
    return rss_kb, fds


def percentile(values: list[float], pct: float) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    if len(ordered) == 1:
        return ordered[0]
    index = min(len(ordered) - 1, max(0, round((pct / 100.0) * (len(ordered) - 1))))
    return ordered[index]


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--duration", type=float, default=60.0, help="wall-clock soak seconds (86400 = 24 h)")
    parser.add_argument("--interval", type=float, default=5.0, help="seconds between AI cycle runs")
    parser.add_argument("--fault-first-delay", type=float, default=3.0)
    parser.add_argument("--fault-every", type=float, default=8.0)
    parser.add_argument("--progress-interval", type=float, default=30.0)
    parser.add_argument("--bind", default="127.0.0.1:5321")
    parser.add_argument("--bin", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--fixture", type=Path, default=DEFAULT_FIXTURE)
    parser.add_argument("--workdir", type=Path, default=None)
    parser.add_argument("--summary", type=Path, default=ROOT / "docs" / "soak-smoke-v3.json")
    parser.add_argument("--progress", type=Path, default=None)
    parser.add_argument("--queue-capacity", type=int, default=4)
    parser.add_argument("--cycles-per-run", type=int, default=2)
    parser.add_argument("--scenario", action="append", default=None, help="scenario rotation; default normal,storm,low_temp")
    parser.add_argument("--skip-faults", action="store_true")
    parser.add_argument("--faults", default=",".join(REQUIRED_FAULTS), help="comma-separated fault order")
    parser.add_argument("--gate-out", type=Path, default=None, help="also auto-evaluate the Cutover gate from this soak summary and write JSON here")
    parser.add_argument("--accelerated-equivalent", action="store_true", help="run the accelerated 24 h-equivalent soak: compressed hourly batches + repeated fault rounds instead of wall-clock 24 h")
    parser.add_argument("--accelerated-batches", type=int, default=24, help="accelerated-equivalent: number of hourly batches")
    parser.add_argument("--accelerated-cycles-per-batch", type=int, default=15, help="accelerated-equivalent: internal AI control cycles per compressed hourly batch (15 = 4-minute cadence; 24x15=360 decision cycles)")
    parser.add_argument("--accelerated-fault-rounds", type=int, default=3, help="accelerated-equivalent: complete rounds of all four fault domains")
    parser.add_argument("--accelerated-max-seconds", type=float, default=900.0, help="accelerated-equivalent: abort/fail honestly if wall clock exceeds this")
    args = parser.parse_args()

    if not args.bin.exists():
        print(f"missing binary: {args.bin} (build release first)", file=sys.stderr)
        return 2
    fixture = json.loads(args.fixture.read_text())
    if args.workdir:
        args.workdir.mkdir(parents=True, exist_ok=True)
        workdir = args.workdir
    else:
        import tempfile
        workdir = Path(tempfile.mkdtemp(prefix="aquapilot-soak-v3-"))
    db_path = workdir / "aquapilot.sqlite"
    log_path = workdir / "service.log"
    progress_path = args.progress or args.summary.with_name(args.summary.stem + ".progress.json")
    scenarios = args.scenario or ["normal", "storm", "low_temp"]
    fault_order = [] if args.skip_faults else [item.strip() for item in args.faults.split(",") if item.strip()]
    unknown_faults = [item for item in fault_order if item not in REQUIRED_FAULTS]
    if unknown_faults:
        print(f"unknown faults: {unknown_faults}", file=sys.stderr)
        return 2

    # Local OpenAI-compatible mock LLM (loopback only).
    stub = ThreadingHTTPServer(("127.0.0.1", 0), MockLlmHandler)
    stub_port = stub.server_address[1]
    threading.Thread(target=stub.serve_forever, daemon=True).start()

    base = f"http://{args.bind}"
    process: subprocess.Popen | None = None
    log_handle = None
    started = time.time()
    started_at_unix = int(started)
    deadline = time.monotonic() + args.duration
    last_progress = 0.0

    # Counters.
    cycles_submitted = 0
    cycles_succeeded = 0
    cycles_failed = 0
    cycle_latencies_ms: list[float] = []
    ai_totals = {
        "executed_actions": 0,
        "guardrail_blocks": 0,
        "guardrail_fallbacks": 0,
        "estimation_blocks": 0,
        "mpc_candidates_generated": 0,
        "mpc_executed": 0,
        "strategy_executed": 0,
        "llm_cycles": 0,
        "fallback_cycles": 0,
        "degraded_runs": 0,
        "cycles_executed_total": 0,
        "decision_steps_total": 0,
        "field_write_runs": 0,
        "simulation_only_runs": 0,
    }
    estimation = {"submitted": 0, "succeeded": 0, "failed": 0}
    experiments = {
        "submitted": 0,
        "accepted_202": 0,
        "replayed_200": 0,
        "queue_full_429": 0,
        "request_failures": 0,
        "cancelled_after_fault": 0,
    }
    health_failures = 0
    request_failures = 0
    max_rss_kb = 0
    max_open_fds = 0
    restarts = 0
    last_cycle_id: str | None = None
    last_status_counts: dict[str, int] = {}
    faults: dict[str, dict] = {
        name: {"triggered": False, "verified": False, "verified_count": 0, "attempts": 0, "detail": None}
        for name in REQUIRED_FAULTS
    }
    phase = "starting"
    reasons: list[str] = []
    benchmark_snapshot = None
    standards_snapshot = None
    stop_requested = False

    def db_bytes() -> int:
        total = 0
        for suffix in ("", "-wal", "-shm"):
            candidate = Path(str(db_path) + suffix)
            if candidate.exists():
                total += candidate.stat().st_size
        return total

    def service_env() -> dict:
        env = {
            **os.environ,
            "RUST_LOG": "info",
            "AQUAPILOT_AI_BASE_URL": f"http://127.0.0.1:{stub_port}/v1",
            "AQUAPILOT_AI_MODEL": "soak-mock",
            "AQUAPILOT_AI_TIMEOUT_SECONDS": "2",
            "AQUAPILOT_FIELD_WATCHDOG_POLL_SECONDS": "1",
            "AQUAPILOT_RATE_LIMIT_PER_MIN": "100000",
        }
        for key in ("AQUAPILOT_TOKENS", "AQUAPILOT_API_TOKEN"):
            env.pop(key, None)
        return env

    def start_service() -> None:
        nonlocal process, log_handle
        log_handle = log_path.open("ab")
        log_handle.write(f"\n=== soak_v3 service start {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())} ===\n".encode())
        log_handle.flush()
        process = subprocess.Popen(
            [
                str(args.bin), "serve", "--bind", args.bind,
                "--db", str(db_path), "--queue-capacity", str(args.queue_capacity),
            ],
            stdout=log_handle,
            stderr=subprocess.STDOUT,
            env=service_env(),
            start_new_session=True,
        )
        deadline_health = time.monotonic() + 20.0
        while time.monotonic() < deadline_health:
            if process.poll() is not None:
                raise RuntimeError(f"service exited with code {process.returncode}")
            try:
                status, payload = http_json(f"{base}/api/health", timeout=3)
                if status == 200:
                    return
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                time.sleep(0.2)
        raise RuntimeError("service did not become healthy")

    def stop_service() -> int | None:
        nonlocal process, log_handle
        code = None
        if process is not None:
            if process.poll() is None:
                try:
                    process.terminate()
                except ProcessLookupError:
                    pass
                try:
                    code = process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    try:
                        process.kill()
                    except ProcessLookupError:
                        pass
                    code = process.wait(timeout=5)
            else:
                code = process.returncode
            process = None
        if log_handle is not None:
            try:
                log_handle.close()
            except OSError:
                pass
            log_handle = None
        return code

    def sample_metrics() -> None:
        nonlocal max_rss_kb, max_open_fds
        if process is not None and process.poll() is None:
            rss, fds = read_metrics(process.pid)
            max_rss_kb = max(max_rss_kb, rss)
            max_open_fds = max(max_open_fds, fds)

    def health_check_fault() -> None:
        nonlocal health_failures
        try:
            status, _ = http_json(f"{base}/api/health", timeout=5)
            if status != 200:
                health_failures += 1
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            health_failures += 1

    def write_progress(final: bool = False) -> None:
        nonlocal last_progress
        elapsed = time.time() - started
        payload = {
            "schema": "aquapilot.soak.v3.progress",
            "requested_duration_seconds": args.duration,
            "started_at_unix": started_at_unix,
            "elapsed_seconds": round(elapsed, 3),
            "updated_at_unix": int(time.time()),
            "completed_24h": bool(final and args.duration >= 86400 and elapsed >= 86400),
            "phase": phase,
            "binary": str(args.bin),
            "db_path": str(db_path),
            "service_log": str(log_path),
            "cycles": {"submitted": cycles_submitted, "succeeded": cycles_succeeded, "failed": cycles_failed, "last_cycle_id": last_cycle_id},
            "ai_totals": ai_totals,
            "estimation": estimation,
            "experiments": experiments,
            "request_failures": request_failures,
            "health_failures": health_failures,
            "max_rss_kb": max_rss_kb,
            "max_open_fds": max_open_fds,
            "db_bytes": db_bytes(),
            "restarts": restarts,
            "faults": faults,
            "service_alive": bool(process is not None and process.poll() is None),
            "note": "final checkpoint" if final else "periodic checkpoint; final summary is written only when the soak completes",
        }
        try:
            progress_path.parent.mkdir(parents=True, exist_ok=True)
            tmp = progress_path.with_name(progress_path.name + ".tmp")
            tmp.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n")
            tmp.replace(progress_path)
        except OSError:
            pass
        last_progress = time.monotonic()

    def submit_experiment(sequence: int) -> tuple[int, dict | None]:
        body = json.dumps({
            "name": f"soak-v3-exp-{sequence}",
            "model": "asm1",
            "config": fixture,
            "duration_min": 180,
            "dt_min": 1,
            "sample_every_min": 60,
        }).encode()
        experiments["submitted"] += 1
        try:
            status, payload = http_json(
                f"{base}/api/v1/experiments",
                method="POST",
                body=body,
                headers={
                    "Content-Type": "application/json",
                    "Idempotency-Key": f"soak-v3-{os.getpid()}-{sequence}",
                },
                timeout=10,
            )
        except (urllib.error.URLError, TimeoutError, ConnectionError) as error:
            experiments["request_failures"] += 1
            print(f"experiment submit failed: {error}", file=sys.stderr)
            return 0, None
        if status == 202:
            experiments["accepted_202"] += 1
        elif status == 200:
            experiments["replayed_200"] += 1
        elif status == 429:
            experiments["queue_full_429"] += 1
        else:
            experiments["request_failures"] += 1
        return status, payload

    def list_all_experiments() -> list[dict]:
        items: list[dict] = []
        cursor = ""
        while True:
            query = "limit=100" + (f"&cursor={cursor}" if cursor else "")
            _, page = http_json(f"{base}/api/v1/experiments?{query}", timeout=10)
            items.extend(page.get("items", []))
            cursor = page.get("cursor") or ""
            if not cursor:
                break
        return items

    def run_estimation() -> None:
        estimation["submitted"] += 1
        body = json.dumps({
            "name": "soak-v3-ekf",
            "scenario": "clean",
            "duration_min": 1440,
            "sample_every_min": 30,
        }).encode()
        try:
            status, _ = http_json(
                f"{base}/api/v1/estimation/runs",
                method="POST",
                body=body,
                headers={"Content-Type": "application/json"},
                timeout=20,
            )
            if status in (200, 201):
                estimation["succeeded"] += 1
            else:
                estimation["failed"] += 1
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            estimation["failed"] += 1

    def run_ai_cycle(name: str, cycles: int, scenario: str, sensor_faults: list | None = None) -> tuple[str, dict | None, float]:
        nonlocal cycles_submitted, cycles_succeeded, cycles_failed, request_failures, last_cycle_id
        cycles_submitted += 1
        body = {
            "name": name,
            "model": "asm2d",
            "mode": "auto",
            "cycles": cycles,
            "warmup_min": 1440.0,
            "cycle_min": 60.0,
            "mpc_enabled": True,
            "scenario": scenario,
            "field_policy": "simulation",
        }
        if sensor_faults:
            body["sensor_faults"] = sensor_faults
        begun = time.perf_counter()
        try:
            status, created = http_json(
                f"{base}/api/v1/ai/cycles",
                method="POST",
                body=json.dumps(body).encode(),
                headers={"Content-Type": "application/json"},
                timeout=15,
            )
        except (urllib.error.URLError, TimeoutError, ConnectionError) as error:
            request_failures += 1
            cycles_failed += 1
            print(f"AI cycle submit failed: {error}", file=sys.stderr)
            return "request_failed", None, (time.perf_counter() - begun) * 1000
        if status != 202:
            request_failures += 1
            cycles_failed += 1
            print(f"AI cycle rejected: HTTP {status} {created}", file=sys.stderr)
            return "rejected", created, (time.perf_counter() - begun) * 1000
        cycle_id = created.get("id")
        if not cycle_id:
            request_failures += 1
            cycles_failed += 1
            return "missing_id", created, (time.perf_counter() - begun) * 1000
        last_cycle_id = cycle_id
        terminal_status = "unknown"
        detail = None
        poll_deadline = time.monotonic() + 240.0
        while time.monotonic() < poll_deadline:
            try:
                get_status, detail = http_json(f"{base}/api/v1/ai/cycles/{cycle_id}", timeout=10)
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                get_status, detail = 0, None
            if get_status == 200 and isinstance(detail, dict) and detail.get("status") != "running":
                terminal_status = str(detail.get("status"))
                break
            time.sleep(0.25)
        latency_ms = (time.perf_counter() - begun) * 1000
        cycle_latencies_ms.append(latency_ms)
        if terminal_status == "succeeded" and isinstance(detail, dict):
            cycles_succeeded += 1
            summary = detail.get("summary") or {}
            ai_totals["cycles_executed_total"] += int(summary.get("cycles_completed") or 0)
            ai_totals["executed_actions"] += int(summary.get("executed_actions") or 0)
            ai_totals["guardrail_blocks"] += int(summary.get("guardrail_blocks") or 0)
            ai_totals["guardrail_fallbacks"] += int(summary.get("guardrail_fallbacks") or 0)
            ai_totals["estimation_blocks"] += int(summary.get("estimation_blocks") or 0)
            ai_totals["mpc_candidates_generated"] += int(summary.get("mpc_candidates_generated") or 0)
            ai_totals["mpc_executed"] += int(summary.get("mpc_executed") or 0)
            ai_totals["strategy_executed"] += int(summary.get("strategy_executed") or 0)
            ai_totals["llm_cycles"] += int(summary.get("llm_cycles") or 0)
            ai_totals["fallback_cycles"] += int(summary.get("fallback_cycles") or 0)
            if summary.get("degraded") is True:
                ai_totals["degraded_runs"] += 1
            if summary.get("field_write") is True:
                ai_totals["field_write_runs"] += 1
            if summary.get("simulation_only") is True:
                ai_totals["simulation_only_runs"] += 1
            ai_totals["decision_steps_total"] += len(detail.get("steps") or [])
        else:
            cycles_failed += 1
            print(f"AI cycle {cycle_id} terminal={terminal_status}", file=sys.stderr)
        return terminal_status, detail, latency_ms

    # ---- Fault injectors -------------------------------------------------
    def fault_llm_timeout() -> None:
        entry = faults["llm_timeout"]
        entry["triggered"] = True
        entry["attempts"] += 1
        LLM_STATE["delay_seconds"] = 4.0
        try:
            phase = "fault:llm_timeout"
            status, detail, latency_ms = run_ai_cycle("soak-v3-fault-llm-timeout", 1, "normal")
            summary = (detail or {}).get("summary") or {}
            verified = (
                status == "succeeded"
                and summary.get("degraded") is True
                and int(summary.get("fallback_cycles") or 0) >= 1
                and int(summary.get("llm_cycles") or 0) == 0
            )
            entry["verified"] = verified
            entry["verified_count"] = int(entry.get("verified_count") or 0) + int(bool(verified))
            entry["detail"] = {
                "run_id": (detail or {}).get("id"),
                "status": status,
                "degraded": summary.get("degraded"),
                "llm_cycles": summary.get("llm_cycles"),
                "fallback_cycles": summary.get("fallback_cycles"),
                "fallback_reason": summary.get("fallback_reason"),
                "latency_ms": round(latency_ms, 1),
                "llm_timeout_seconds": 2,
                "mock_delay_seconds": 4.0,
            }
        finally:
            LLM_STATE["delay_seconds"] = 0.0

    def fault_sensor_fault() -> None:
        entry = faults["sensor_fault"]
        entry["triggered"] = True
        entry["attempts"] += 1
        phase = "fault:sensor_fault"
        status, detail, latency_ms = run_ai_cycle(
            "soak-v3-fault-sensor-offline",
            1,
            "normal",
            sensor_faults=[{"sensor": "do", "kind": "offline", "start_min": 0, "end_min": 360}],
        )
        summary = (detail or {}).get("summary") or {}
        verified = (
            status == "succeeded"
            and int(summary.get("estimation_blocks") or 0) >= 1
            and int(summary.get("executed_actions") or 0) == 0
        )
        entry["verified"] = verified
        entry["verified_count"] = int(entry.get("verified_count") or 0) + int(bool(verified))
        entry["detail"] = {
            "run_id": (detail or {}).get("id"),
            "status": status,
            "estimation_blocks": summary.get("estimation_blocks"),
            "executed_actions": summary.get("executed_actions"),
            "zero_violation_execution": summary.get("zero_violation_execution"),
            "sensor_fault": "do offline",
            "latency_ms": round(latency_ms, 1),
        }

    def fault_queue_full() -> None:
        entry = faults["queue_full"]
        entry["triggered"] = True
        entry["attempts"] += 1
        phase = "fault:queue_full"
        accepted_ids: list[str] = []
        burst = args.queue_capacity + 6
        for index in range(burst):
            status, payload = submit_experiment(9000 + index + entry["attempts"] * 100)
            if status == 202 and isinstance(payload, dict) and payload.get("id"):
                accepted_ids.append(str(payload["id"]))
        if experiments["queue_full_429"] == 0:
            # One more burst if the worker drained too fast to hit the cap.
            for index in range(args.queue_capacity * 2 + 2):
                status, payload = submit_experiment(9500 + index + entry["attempts"] * 100)
                if status == 202 and isinstance(payload, dict) and payload.get("id"):
                    accepted_ids.append(str(payload["id"]))
        # Cancel accepted work so it cannot starve the rest of the soak.
        for exp_id in accepted_ids:
            try:
                status, _ = http_json(
                    f"{base}/api/v1/experiments/{exp_id}/cancel",
                    method="POST",
                    body=b"",
                    timeout=5,
                )
                if status in (200, 202):
                    experiments["cancelled_after_fault"] += 1
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                pass
        # Wait for queue to drain (bounded).
        drain_deadline = time.monotonic() + 30.0
        active = None
        while time.monotonic() < drain_deadline:
            try:
                _, health = http_json(f"{base}/api/health", timeout=5)
                active = (health.get("queue") or {}).get("active")
                if active == 0:
                    break
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                pass
            time.sleep(0.5)
        verified = experiments["queue_full_429"] >= 1
        entry["verified"] = verified
        entry["verified_count"] = int(entry.get("verified_count") or 0) + int(bool(verified))
        entry["detail"] = {
            "queue_capacity": args.queue_capacity,
            "burst": burst,
            "accepted_this_fault": len(accepted_ids),
            "queue_full_429_total": experiments["queue_full_429"],
            "cancelled_after_fault_total": experiments["cancelled_after_fault"],
            "queue_active_after_drain": active,
        }

    def fault_service_restart() -> None:
        nonlocal restarts
        entry = faults["service_restart"]
        entry["triggered"] = True
        entry["attempts"] += 1
        phase = "fault:service_restart"
        before_cycle = last_cycle_id
        before_succeeded = cycles_succeeded
        stop_service()
        restarts += 1
        start_service()
        persisted = False
        if before_cycle:
            try:
                get_status, detail = http_json(f"{base}/api/v1/ai/cycles/{before_cycle}", timeout=10)
                persisted = get_status == 200 and isinstance(detail, dict) and detail.get("status") == "succeeded"
            except (urllib.error.URLError, TimeoutError, ConnectionError):
                persisted = False
        status, detail, latency_ms = run_ai_cycle("soak-v3-fault-post-restart", 1, "normal")
        verified = persisted and status == "succeeded" and cycles_succeeded > before_succeeded
        entry["verified"] = verified
        entry["verified_count"] = int(entry.get("verified_count") or 0) + int(bool(verified))
        entry["detail"] = {
            "restarts": restarts,
            "previous_cycle_id": before_cycle,
            "previous_cycle_persisted_succeeded": persisted,
            "post_restart_run_id": (detail or {}).get("id"),
            "post_restart_status": status,
            "post_restart_latency_ms": round(latency_ms, 1),
        }

    fault_fns = {
        "llm_timeout": fault_llm_timeout,
        "sensor_fault": fault_sensor_fault,
        "queue_full": fault_queue_full,
        "service_restart": fault_service_restart,
    }

    try:
        phase = "start"
        start_service()
        health_time = 0.0
        sample_metrics()
        # Capture benchmark evidence once for the automatic Cutover gate.
        try:
            status, benchmark_snapshot = http_json(f"{base}/api/v1/benchmarks", timeout=120)
            if status != 200:
                benchmark_snapshot = None
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            benchmark_snapshot = None
        try:
            status, standards_snapshot = http_json(f"{base}/api/v1/standards/industrial", timeout=30)
            if status != 200:
                standards_snapshot = None
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            standards_snapshot = None
        if benchmark_snapshot is not None:
            (workdir / "benchmarks.json").write_text(json.dumps(benchmark_snapshot, ensure_ascii=False) + "\n")
        if standards_snapshot is not None:
            (workdir / "standards.json").write_text(json.dumps(standards_snapshot, ensure_ascii=False) + "\n")

        accelerated = bool(args.accelerated_equivalent)
        accelerated_started = time.monotonic()
        accel_batches_completed = 0
        accel_fault_rounds_verified = 0
        accel_target_cycles = args.accelerated_batches * args.accelerated_cycles_per_batch
        sequence = 0
        scenario_index = 0
        if accelerated:
            phase = "accelerated_batches"
            for batch_index in range(1, args.accelerated_batches + 1):
                if time.monotonic() - accelerated_started > args.accelerated_max_seconds:
                    reasons.append(f"accelerated wall-clock budget exceeded during batches ({args.accelerated_max_seconds}s)")
                    break
                sequence += 1
                phase = f"accelerated_batch_{batch_index}"
                scenario = scenarios[scenario_index % len(scenarios)]
                scenario_index += 1
                status, _detail, _latency = run_ai_cycle(
                    f"soak-v3-accelerated-batch-{batch_index} {scenario}",
                    args.accelerated_cycles_per_batch,
                    scenario,
                )
                if status != "succeeded":
                    break
                accel_batches_completed += 1
                run_estimation()
                health_check_fault()
                sample_metrics()
                write_progress()
            phase = "accelerated_faults"
            for round_index in range(args.accelerated_fault_rounds):
                if time.monotonic() - accelerated_started > args.accelerated_max_seconds:
                    reasons.append(f"accelerated wall-clock budget exceeded during fault rounds ({args.accelerated_max_seconds}s)")
                    break
                round_ok = True
                for fault_name in fault_order:
                    if time.monotonic() - accelerated_started > args.accelerated_max_seconds:
                        round_ok = False
                        break
                    fault_fns[fault_name]()
                    round_ok = round_ok and bool(faults[fault_name]["verified"])
                    health_check_fault()
                    sample_metrics()
                if round_ok:
                    accel_fault_rounds_verified += 1
                write_progress()
            # keep the final phase descriptive
            phase = "finalizing"
        else:
            next_fault_at = time.monotonic() + max(0.0, args.fault_first_delay)
            fault_index = 0
            while time.monotonic() < deadline:
                now = time.monotonic()
                if fault_index < len(fault_order) and now >= next_fault_at:
                    fault_name = fault_order[fault_index]
                    fault_fns[fault_name]()
                    fault_index += 1
                    next_fault_at = time.monotonic() + max(0.0, args.fault_every)
                else:
                    sequence += 1
                    phase = f"normal_cycle_{sequence}"
                    scenario = scenarios[scenario_index % len(scenarios)]
                    scenario_index += 1
                    run_ai_cycle(f"soak-v3-cycle-{sequence} {scenario}", args.cycles_per_run, scenario)
                    run_estimation()
                health_check_fault()
                sample_metrics()
                if time.monotonic() - last_progress >= args.progress_interval:
                    write_progress()
                now = time.monotonic()
                if now >= deadline:
                    break
                wait = min(args.interval, deadline - now)
                if fault_index < len(fault_order):
                    wait = min(wait, max(0.0, next_fault_at - now))
                if wait > 0:
                    time.sleep(wait)

        phase = "finalizing"
        sample_metrics()
        try:
            statuses: dict[str, int] = {}
            for item in list_all_experiments():
                statuses[item.get("status", "unknown")] = statuses.get(item.get("status", "unknown"), 0) + 1
            last_status_counts = statuses
        except Exception as error:  # noqa: BLE001
            last_status_counts = {"census_error": 1}
            print(f"experiment census failed: {error}", file=sys.stderr)
    except Exception as error:  # noqa: BLE001 - still write an honest failed summary
        phase = f"aborted: {error}"
        print(f"soak aborted: {error}", file=sys.stderr)
    finally:
        sample_metrics()
        try:
            stop_service()
        except Exception as error:  # noqa: BLE001
            print(f"stop service failed: {error}", file=sys.stderr)
        stub.shutdown()
        stub.server_close()

    elapsed = time.time() - started
    finished_at = int(time.time())
    required_ok = all(faults[name]["verified"] for name in REQUIRED_FAULTS)
    accelerated = bool(args.accelerated_equivalent)
    min_fault_verified = min(int(faults[name].get("verified_count") or 0) for name in REQUIRED_FAULTS)
    accel_checks = {
        "batches_target": args.accelerated_batches,
        "batches_completed": accel_batches_completed,
        "cycles_target": accel_target_cycles,
        "cycles_completed": int(ai_totals.get("cycles_executed_total") or 0),
        "fault_rounds_target": args.accelerated_fault_rounds,
        "fault_rounds_verified": accel_fault_rounds_verified if accelerated else 0,
        "min_fault_verified_count": min_fault_verified,
        "service_restart_target": args.accelerated_fault_rounds,
        "service_restarts": restarts,
        "request_failures": request_failures,
        "health_failures": health_failures,
        "cycles_failed": cycles_failed,
        "max_rss_kb": max_rss_kb,
        "max_open_fds": max_open_fds,
    } if accelerated else {}
    accel_reasons = []
    if accelerated:
        if accel_batches_completed < args.accelerated_batches:
            accel_reasons.append(f"batches_completed {accel_batches_completed} < {args.accelerated_batches}")
        if int(ai_totals.get("cycles_executed_total") or 0) < accel_target_cycles:
            accel_reasons.append(f"decision cycles {ai_totals.get('cycles_executed_total')} < {accel_target_cycles}")
        if accel_fault_rounds_verified < args.accelerated_fault_rounds:
            accel_reasons.append(f"verified fault rounds {accel_fault_rounds_verified} < {args.accelerated_fault_rounds}")
        if min_fault_verified < args.accelerated_fault_rounds:
            accel_reasons.append(f"min fault verified_count {min_fault_verified} < {args.accelerated_fault_rounds}")
        if restarts < args.accelerated_fault_rounds:
            accel_reasons.append(f"service restarts {restarts} < {args.accelerated_fault_rounds}")
        if request_failures:
            accel_reasons.append(f"request_failures={request_failures}")
        if health_failures:
            accel_reasons.append(f"health_failures={health_failures}")
        if cycles_failed:
            accel_reasons.append(f"cycles_failed={cycles_failed}")
        if max_rss_kb > 1_500_000:
            accel_reasons.append(f"max_rss_kb={max_rss_kb} > 1500000")
        if max_open_fds > 512:
            accel_reasons.append(f"max_open_fds={max_open_fds} > 512")
        if elapsed > args.accelerated_max_seconds:
            accel_reasons.append(f"elapsed={elapsed:.1f}s > max {args.accelerated_max_seconds}s")
    accel_passed = bool(accelerated and not accel_reasons and required_ok)
    wall_clock_pass = bool(
        args.duration >= 86400
        and elapsed >= 86400
        and request_failures == 0
        and health_failures == 0
        and cycles_failed == 0
        and cycles_succeeded > 0
        and required_ok
    )
    soak_24h_pass = bool(wall_clock_pass or accel_passed)
    if not wall_clock_pass and not accelerated:
        if args.duration < 86400 or elapsed < 86400:
            reasons.append(f"wall-clock duration not 24 h (requested={args.duration}s elapsed={elapsed:.3f}s)")
        if request_failures:
            reasons.append(f"request_failures={request_failures}")
        if health_failures:
            reasons.append(f"health_failures={health_failures}")
        if cycles_failed:
            reasons.append(f"cycles_failed={cycles_failed}")
        if cycles_succeeded <= 0:
            reasons.append("no succeeded AI cycles")
        for name in REQUIRED_FAULTS:
            if not faults[name]["verified"]:
                reasons.append(f"fault {name} not verified")
    elif accelerated:
        reasons.extend(f"accelerated: {item}" for item in accel_reasons)
        if not required_ok:
            for name in REQUIRED_FAULTS:
                if not faults[name]["verified"]:
                    reasons.append(f"fault {name} not verified")
    summary = {
        "schema": "aquapilot.soak.v3",
        "version": "0.2.1",
        "requested_duration_seconds": args.duration,
        "elapsed_seconds": round(elapsed, 3),
        "mode": "accelerated_equivalent_24h" if accelerated else "wall_clock",
        "equivalent_24h": accel_passed,
        "completed_24h": bool(args.duration >= 86400 and elapsed >= 86400),
        "acceleration": {
            "enabled": accelerated,
            "strategy": "compressed-hour-blocks" if accelerated else None,
            "definition": (
                f"{args.accelerated_batches} compressed hourly batches x {args.accelerated_cycles_per_batch} autonomous decision cycles = {accel_target_cycles} decision cycles "
                f"(equivalent to 24 h at {60.0 / max(1, args.accelerated_cycles_per_batch):.1f}-minute control cadence) + "
                f"{args.accelerated_fault_rounds} complete verified fault rounds (4 domains each) + "
                f"{args.accelerated_fault_rounds} service restarts; zero failures; RSS <= 1.5 GB; FDs <= 512"
            ),
            "target": {
                "batches": args.accelerated_batches,
                "cycles_per_batch": args.accelerated_cycles_per_batch,
                "decision_cycles": accel_target_cycles,
                "fault_rounds": args.accelerated_fault_rounds,
                "max_seconds": args.accelerated_max_seconds,
            },
            "observed": accel_checks,
            "passed": accel_passed,
            "wall_clock_seconds": round(elapsed, 3),
            "reasons": accel_reasons,
        } if accelerated else None,
        "started_at_unix": started_at_unix,
        "finished_at_unix": finished_at,
        "phase_final": phase,
        "binary": str(args.bin),
        "binary_size_bytes": args.bin.stat().st_size if args.bin.exists() else None,
        "binary_sha256": sha256_file(args.bin) if args.bin.exists() else None,
        "db_path": str(db_path),
        "workdir": str(workdir),
        "service_log": str(log_path),
        "policy": "simulation",
        "field_write_expected": False,
        "real_gateway": False,
        "cycles": {
            "submitted": cycles_submitted,
            "succeeded": cycles_succeeded,
            "failed": cycles_failed,
            "cycles_requested_per_run": args.accelerated_cycles_per_batch if args.accelerated_equivalent else args.cycles_per_run,
            "latency_ms": {
                "count": len(cycle_latencies_ms),
                "p50": round(statistics.median(cycle_latencies_ms), 2) if cycle_latencies_ms else 0.0,
                "p95": round(percentile(cycle_latencies_ms, 95), 2),
                "max": round(max(cycle_latencies_ms), 2) if cycle_latencies_ms else 0.0,
            },
        },
        "ai_totals": ai_totals,
        "estimation": estimation,
        "experiments": {**experiments, "final_status_counts": last_status_counts},
        "request_failures": request_failures,
        "health_failures": health_failures,
        "max_rss_kb": max_rss_kb,
        "max_open_fds": max_open_fds,
        "db_bytes": db_bytes(),
        "db_bytes_note": "main + WAL + SHM",
        "restarts": restarts,
        "faults": faults,
        "mock_llm_requests": LLM_STATE["requests"],
        "benchmark_snapshot": benchmark_snapshot,
        "standards_snapshot": standards_snapshot,
        "soak_gate": {
            "soak_24h_pass": soak_24h_pass,
            "mode": "accelerated_equivalent_24h" if accelerated else "wall_clock",
            "equivalent_24h": accel_passed,
            "wall_clock_24h_pass": wall_clock_pass,
            "required_faults": REQUIRED_FAULTS,
            "all_faults_verified": required_ok,
            "reasons": reasons,
        },
        "note": "simulation policy only: field_write_runs must be 0 and real_gateway=false; wall-clock short runs are smoke tests, not 24 h acceptance; accelerated_equivalent_24h is a transparent compressed-workload acceptance mode and keeps completed_24h=false",
    }
    args.summary.parent.mkdir(parents=True, exist_ok=True)
    tmp = args.summary.with_name(args.summary.name + ".tmp")
    tmp.write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n")
    tmp.replace(args.summary)
    gate_result = None
    if args.gate_out is not None:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import cutover_gate_v3  # noqa: PLC0415 - local script import at runtime

        asm2d_path = ROOT / "docs" / "cutover" / "asm2d-30d-v2-summary.json"
        bod5_path = ROOT / "docs" / "cutover" / "bod5-validation.json"
        rollback_path = ROOT / "docs" / "cutover" / "rollback-drill-v0.3.0.json"
        asm2d, _ = cutover_gate_v3.read_json(asm2d_path)
        bod5, _ = cutover_gate_v3.read_json(bod5_path)
        rollback, _ = cutover_gate_v3.read_json(rollback_path)
        gate_result = cutover_gate_v3.evaluate(
            benchmarks=benchmark_snapshot,
            standards=standards_snapshot,
            soak=summary,
            asm2d=asm2d,
            bod5_validation=bod5,
            rollback_drill=rollback,
            evidence_paths={
                "benchmarks": str(workdir / "benchmarks.json"),
                "standards": str(workdir / "standards.json"),
                "soak": str(args.summary),
                "asm2d": str(asm2d_path),
                "bod5_validation": str(bod5_path),
                "rollback_drill": str(rollback_path),
                "api_rollback": str(ROOT / "docs" / "cutover" / "api-rollback.json"),
            },
            benchmarks_error=None if benchmark_snapshot is not None else "benchmark snapshot unavailable during soak",
        )
        cutover_gate_v3.write_json(args.gate_out, gate_result)
    write_progress(final=True)
    print(json.dumps({
        "summary": str(args.summary),
        "progress": str(progress_path),
        "completed_24h": summary["completed_24h"],
        "soak_24h_pass": soak_24h_pass,
        "elapsed_seconds": summary["elapsed_seconds"],
        "cycles": summary["cycles"],
        "faults": {k: v["verified"] for k, v in faults.items()},
        "reasons": reasons,
        "gate_out": str(args.gate_out) if args.gate_out else None,
        "gate_verdict": gate_result["verdict"] if gate_result else None,
        "gate_fail_ids": gate_result["summary"]["fail_ids"] if gate_result else None,
    }, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
