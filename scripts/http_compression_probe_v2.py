#!/usr/bin/env python3
"""Live-release HTTP compression + ETag revalidation probe (v0.2.28+).

Starts the release binary on a loopback port, then verifies:
- `/` negotiated gzip is sent with `Content-Encoding: gzip` and is smaller than raw;
- `/` ETag revalidation returns 304 with an empty body;
- large JSON API responses (`/api/openapi.json`) are gzip-compressed too.
"""

from __future__ import annotations

import argparse
import gzip
import json
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import _harness  # noqa: E402

DEFAULT_BIN = Path(__file__).resolve().parents[1] / "rust-v2" / "target" / "release" / "aquapilot-v2"


def fetch(url: str, headers: dict[str, str] | None = None):
    request = urllib.request.Request(url, headers=headers or {})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, dict(response.headers.items()), response.read()
    except urllib.error.HTTPError as error:
        return error.code, dict(error.headers.items()), error.read()


def header(headers: dict[str, str], name: str) -> str:
    for key, value in headers.items():
        if key.lower() == name.lower():
            return value
    return ""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()

    process, base, _db, temp_dir = _harness.start_service(args.bin)
    try:
        health = _harness.wait_health(base, process)
        raw_status, raw_headers, raw_body = fetch(base + "/")
        gz_status, gz_headers, gz_body = fetch(base + "/", {"Accept-Encoding": "gzip"})
        etag = header(gz_headers, "etag")
        cond_status, cond_headers, cond_body = fetch(
            base + "/", {"Accept-Encoding": "gzip", "If-None-Match": etag}
        )
        api_raw_status, _, api_raw = fetch(base + "/api/openapi.json")
        api_gz_status, api_gz_headers, api_gz = fetch(
            base + "/api/openapi.json", {"Accept-Encoding": "gzip"}
        )
        decoded = b""
        if gz_status == 200 and header(gz_headers, "content-encoding") == "gzip":
            decoded = gzip.decompress(gz_body)
        report = {
            "base": base,
            "version": health.get("version"),
            "raw_console": {"status": raw_status, "bytes": len(raw_body)},
            "gzip_console": {
                "status": gz_status,
                "bytes": len(gz_body),
                "content_encoding": header(gz_headers, "content-encoding"),
                "vary": header(gz_headers, "vary"),
                "decoded_bytes": len(decoded),
                "decoded_matches_raw": decoded == raw_body,
            },
            "console_saved_percent": round(100 * (1 - len(gz_body) / max(1, len(raw_body))), 2),
            "etag": etag,
            "revalidation": {
                "status": cond_status,
                "bytes": len(cond_body),
                "etag": header(cond_headers, "etag"),
                "cache_control": header(cond_headers, "cache-control"),
            },
            "openapi": {
                "raw_status": api_raw_status,
                "raw_bytes": len(api_raw),
                "gzip_status": api_gz_status,
                "gzip_bytes": len(api_gz),
                "content_encoding": header(api_gz_headers, "content-encoding"),
            },
            "passed": False,
        }
        tokens = "".join(chr(c) for c in [0x5DE5, 0x827A, 0x7F16, 0x6392, 0x53F0])
        report["checks"] = {
            "console_raw_200": raw_status == 200,
            "console_gzip_200": gz_status == 200,
            "console_gzip_header": header(gz_headers, "content-encoding") == "gzip",
            "console_gzip_smaller": len(gz_body) < len(raw_body) * 0.75,
            "console_gzip_roundtrip": decoded == raw_body,
            "console_vary_accept_encoding": "accept-encoding" in header(gz_headers, "vary").lower(),
            "etag_present": etag.startswith('"') and etag.endswith('"'),
            "revalidation_304_empty": cond_status == 304 and len(cond_body) == 0,
            "revalidation_etag_match": header(cond_headers, "etag") == etag,
            "api_openapi_gzip": api_raw_status == 200
            and api_gz_status == 200
            and header(api_gz_headers, "content-encoding") == "gzip"
            and len(api_gz) < len(api_raw) * 0.5,
            "console_contains_title": tokens.encode("utf-8") in decoded,
            "version_reported": bool(report["version"]),
        }
        report["passed"] = all(report["checks"].values())
        text = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
        if args.out:
            args.out.parent.mkdir(parents=True, exist_ok=True)
            args.out.write_text(text, encoding="utf-8")
        print(text)
        return 0 if report["passed"] else 1
    finally:
        _harness.stop_service(process, temp_dir)


if __name__ == "__main__":
    raise SystemExit(main())
