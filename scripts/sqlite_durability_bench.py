#!/usr/bin/env python3
"""Measure HTTP write latency and read concurrency for SQLite durability modes.

Starts the release binary three times (normal / full / extra), each with its
own temporary database, and measures:
  - POST /api/v1/spare-parts latency (one committed SQLite write per request)
  - GET /api/v1/spare-parts read throughput from concurrent clients

The script is an evidence generator, not a pass/fail gate: absolute numbers
depend on the host disk, filesystem and CPU. It reports measured values and
ratios honestly so operators can choose AQUAPILOT_SQLITE_SYNCHRONOUS.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _harness import DEFAULT_RELEASE_BIN, free_port, http_json, wait_health  # noqa: E402

MODES = ["normal", "full", "extra"]
CLEAN_ENV_PREFIXES = (
    "AQUAPILOT_TOKENS",
    "AQUAPILOT_API_TOKEN",
    "AQUAPILOT_LOCAL_MODEL_URL",
    "AQUAPILOT_AI_BASE_URL",
    "AQUAPILOT_GATEWAY_CONFIG",
    "AQUAPILOT_SQLITE_SYNCHRONOUS",
)


def percentile(sorted_values: list[float], p: float) -> float:
    if not sorted_values:
        return 0.0
    index = min(len(sorted_values) - 1, max(0, round((p / 100.0) * (len(sorted_values) - 1))))
    return sorted_values[index]


def run_mode(binary: Path, mode: str, writes: int, read_threads: int, reads_per_thread: int) -> dict:
    temp_dir = Path(tempfile.mkdtemp(prefix=f"aquapilot-durability-{mode}-"))
    db_path = temp_dir / "bench.sqlite"
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = {k: v for k, v in os.environ.items() if k not in CLEAN_ENV_PREFIXES}
    env.update(
        {
            "AQUAPILOT_SQLITE_SYNCHRONOUS": mode,
            "AQUAPILOT_RATE_LIMIT_PER_MIN": "1000000",
        }
    )
    log_path = temp_dir / "service.log"
    log = log_path.open("w", encoding="utf-8")
    process = subprocess.Popen(
        [str(binary), "serve", "--bind", f"127.0.0.1:{port}", "--db", str(db_path)],
        stdout=log,
        stderr=subprocess.STDOUT,
        cwd=str(Path(__file__).resolve().parents[1]),
        env=env,
    )
    try:
        health = wait_health(base, process)
        observed_mode = health.get("sqlite_synchronous")
        write_latencies_ms: list[float] = []
        for index in range(writes):
            body = {
                "name": f"durability-bench-{mode}-{index}",
                "sku": f"BENCH-{mode}-{index}",
                "unit": "件",
                "on_hand": 1.0,
                "min_quantity": 0.0,
                "location": "Z-99",
            }
            started = time.perf_counter()
            status, payload = http_json(f"{base}/api/v1/spare-parts", method="POST", body=body)
            elapsed_ms = (time.perf_counter() - started) * 1000.0
            if status not in (200, 201):
                raise RuntimeError(f"{mode} write {index} failed: status={status} payload={payload!r}")
            write_latencies_ms.append(elapsed_ms)
        sorted_writes = sorted(write_latencies_ms)

        def read_worker(count: int) -> int:
            errors = 0
            for _ in range(count):
                status, _ = http_json(f"{base}/api/v1/spare-parts")
                if status != 200:
                    errors += 1
            return errors

        started_reads = time.perf_counter()
        with concurrent.futures.ThreadPoolExecutor(max_workers=read_threads) as pool:
            futures = [pool.submit(read_worker, reads_per_thread) for _ in range(read_threads)]
            read_errors = sum(future.result() for future in futures)
        read_elapsed = time.perf_counter() - started_reads
        total_reads = read_threads * reads_per_thread
        return {
            "configured_mode": mode,
            "observed_health_mode": observed_mode,
            "writes": {
                "count": writes,
                "errors": 0,
                "mean_ms": round(statistics.fmean(write_latencies_ms), 3),
                "p50_ms": round(percentile(sorted_writes, 50), 3),
                "p95_ms": round(percentile(sorted_writes, 95), 3),
                "max_ms": round(max(write_latencies_ms), 3),
            },
            "reads": {
                "threads": read_threads,
                "requests": total_reads,
                "errors": read_errors,
                "elapsed_seconds": round(read_elapsed, 3),
                "requests_per_second": round(total_reads / read_elapsed, 1) if read_elapsed > 0 else 0.0,
            },
        }
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=8)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)
        log.close()
        shutil.rmtree(temp_dir, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=DEFAULT_RELEASE_BIN)
    parser.add_argument("--summary", type=Path, required=True)
    parser.add_argument("--writes", type=int, default=50)
    parser.add_argument("--read-threads", type=int, default=8)
    parser.add_argument("--reads-per-thread", type=int, default=30)
    args = parser.parse_args()
    if not args.bin.exists():
        print(f"binary not found: {args.bin}", file=sys.stderr)
        return 1
    digest = hashlib.sha256(args.bin.read_bytes()).hexdigest()
    modes: dict[str, dict] = {}
    for mode in MODES:
        print(f"measuring sqlite synchronous={mode} ...", flush=True)
        modes[mode] = run_mode(args.bin, mode, args.writes, args.read_threads, args.reads_per_thread)
        print(json.dumps(modes[mode], ensure_ascii=False), flush=True)
    normal_write = modes["normal"]["writes"]["p50_ms"]
    full_write = modes["full"]["writes"]["p50_ms"]
    extra_write = modes["extra"]["writes"]["p50_ms"]
    summary = {
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "binary": str(args.bin),
        "binary_sha256": digest,
        "method": "loopback HTTP: POST /api/v1/spare-parts per-write latency; concurrent GET /api/v1/spare-parts throughput",
        "modes": modes,
        "ratios_vs_normal": {
            "full_write_p50": round(full_write / normal_write, 2) if normal_write else None,
            "extra_write_p50": round(extra_write / normal_write, 2) if normal_write else None,
        },
        "notes": "Absolute numbers depend on host CPU/disk/filesystem fsync behavior; compare modes on the same host. This is not a production capacity certification.",
    }
    args.summary.parent.mkdir(parents=True, exist_ok=True)
    args.summary.write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {args.summary}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
