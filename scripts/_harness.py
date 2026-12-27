#!/usr/bin/env python3
"""Shared helpers for AquaPilot V2 acceptance scripts (stdlib only)."""

from __future__ import annotations

import json
import os
import re
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_RELEASE_BIN = ROOT / "rust-v2" / "target" / "release" / "aquapilot-v2"
DEFAULT_DEBUG_BIN = ROOT / "rust-v2" / "target" / "debug" / "aquapilot-v2"


def workspace_version() -> str:
    text = (ROOT / "rust-v2" / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.M)
    if not match:
        raise RuntimeError("workspace version not found in rust-v2/Cargo.toml")
    return match.group(1)


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def http_request(
    url: str,
    method: str = "GET",
    body: dict | None = None,
    token: str | None = None,
    timeout: float = 15,
) -> tuple[int, bytes]:
    data = json.dumps(body).encode("utf-8") if body is not None else None
    headers: dict[str, str] = {}
    if body is not None:
        headers["Content-Type"] = "application/json"
    if token:
        headers["Authorization"] = f"Bearer {token}"
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


def http_json(
    url: str,
    method: str = "GET",
    body: dict | None = None,
    token: str | None = None,
    timeout: float = 15,
) -> tuple[int, object]:
    status, raw = http_request(url, method, body, token, timeout)
    try:
        return status, json.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError):
        return status, raw.decode("utf-8", "replace")


def wait_health(
    base: str,
    process: subprocess.Popen | None = None,
    timeout: float = 25,
) -> dict:
    deadline = time.monotonic() + timeout
    last_error = ""
    while time.monotonic() < deadline:
        if process is not None and process.poll() is not None:
            raise RuntimeError(f"service exited early with code {process.returncode}")
        try:
            status, payload = http_json(f"{base}/api/health", timeout=2)
            if status == 200 and isinstance(payload, dict) and payload.get("ok") is True:
                return payload
            last_error = f"health status={status} payload={payload!r}"
        except Exception as error:  # noqa: BLE001 - startup probe
            last_error = str(error)
        time.sleep(0.15)
    raise RuntimeError(f"service did not become healthy at {base}: {last_error}")


def start_service(
    binary: Path | str,
    env: dict[str, str] | None = None,
    workdir: Path | None = None,
) -> tuple[subprocess.Popen, str, Path, Path]:
    """Start a release/debug binary on a free loopback port with a temp SQLite DB.

    Returns (process, base_url, db_path, temp_dir). Caller must call stop_service.
    """
    binary = Path(binary)
    if not binary.exists():
        raise FileNotFoundError(f"binary not found: {binary}")
    temp_dir = Path(tempfile.mkdtemp(prefix="aquapilot-e2e-"))
    db_path = temp_dir / "aquapilot.sqlite"
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    log_path = temp_dir / "service.log"
    log = log_path.open("w", encoding="utf-8")
    merged_env = {**os.environ, **(env or {})}
    process = subprocess.Popen(
        [str(binary), "serve", "--bind", f"127.0.0.1:{port}", "--db", str(db_path)],
        stdout=log,
        stderr=subprocess.STDOUT,
        cwd=str(workdir or ROOT),
        env=merged_env,
    )
    process._aquapilot_log = log  # type: ignore[attr-defined]
    process._aquapilot_log_path = log_path  # type: ignore[attr-defined]
    return process, base, db_path, temp_dir


def stop_service(process: subprocess.Popen, temp_dir: Path | None = None) -> None:
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=8)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
    log = getattr(process, "_aquapilot_log", None)
    if log is not None:
        log.close()
    if temp_dir is not None:
        shutil.rmtree(temp_dir, ignore_errors=True)
