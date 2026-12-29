#!/usr/bin/env python3
"""Auth/RBAC/OpenAPI contract probe for the running AquaPilot V2 binary."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from _harness import DEFAULT_RELEASE_BIN, http_json, start_service, stop_service, wait_health, workspace_version

READ_PATHS = [
    "/api/metrics",
    "/api/v1/auth/me",
    "/api/v1/assets",
    "/api/v1/assets/{id}",
    "/api/v1/maintenance/orders",
    "/api/v1/spare-parts",
    "/api/v1/spare-parts/{id}",
    "/api/v1/industrial/points",
    "/api/v1/industrial/adapters",
    "/api/v1/industrial/audit",
    "/api/v1/watchdog",
    "/api/v1/automation/field-state",
    "/api/v1/automation/field-confirmations",
    "/api/v1/ai/status",
    "/api/v1/ai/models",
    "/api/v1/ai/cycles",
    "/api/v1/ai/cycles/{id}",
    "/api/v1/experiments",
    "/api/v1/experiments/{id}",
    "/api/v1/experiments/{id}/events",
    "/api/v1/experiments/{id}/samples.csv",
    "/api/v1/experiments/{id}/daily.csv",
    "/api/v1/experiments/{id}/weekly.csv",
    "/api/v1/experiments/{id}/report.md",
    "/api/v1/studies",
    "/api/v1/studies/{id}",
    "/api/v1/studies/{id}/report.md",
    "/api/v1/benchmarks",
    "/api/v1/standards/industrial",
    "/api/v1/datasets",
    "/api/v1/datasets/sample",
    "/api/v1/datasets/public",
    "/api/v1/datasets/{id}",
    "/api/v1/calibrations",
    "/api/v1/calibrations/{id}",
    "/api/v1/estimation/runs",
    "/api/v1/estimation/runs/{id}",
    "/api/v1/autolab/runs",
    "/api/v1/autolab/runs/{id}",
    "/api/v1/knowledge",
    "/api/v1/knowledge/{id}",
    "/api/v1/strategies",
    "/api/v1/strategies/{id}",
    "/api/v1/ml/device",
    "/api/v1/ml/datasets",
    "/api/v1/ml/datasets/{id}",
    "/api/v1/ml/datasets/{id}/csv",
    "/api/v1/ml/runs",
    "/api/v1/ml/runs/{id}",
    "/api/v1/ml/runs/{id}/report.md",
    "/api/v1/workflows/templates",
    "/api/v1/workflows",
    "/api/v1/workflows/{id}",
    "/api/v1/workflow-runs",
    "/api/v1/workflow-runs/{id}",
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=DEFAULT_RELEASE_BIN)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--expected-version", default=workspace_version())
    args = parser.parse_args()

    binary = args.bin.resolve()
    process, base, _, temp_dir = start_service(
        binary,
        env={
            "AQUAPILOT_TOKENS": "viewer-token:viewer,operator-token:operator,admin-token:admin",
            "AQUAPILOT_RATE_LIMIT_PER_MIN": "200",
        },
    )
    try:
        health = wait_health(base, process)
        status, openapi = http_json(f"{base}/api/openapi.json")
        if not isinstance(openapi, dict):
            raise RuntimeError(f"OpenAPI probe failed: {status} {openapi!r}")
        paths = set(openapi["paths"])
        post_ops = sum(1 for item in openapi["paths"].values() for method in item if method.lower() == "post")
        openapi_missing_reads = sorted(set(READ_PATHS) - paths)
        zero = "00000000-0000-0000-0000-000000000000"
        unauth_exceptions: list[list[str | int]] = []
        viewer_exceptions: list[list[str | int]] = []
        admin_only = "/api/v1/industrial/audit"
        for path in READ_PATHS:
            url = path.replace("{id}", zero)
            status, _ = http_json(f"{base}{url}")
            if status != 401:
                unauth_exceptions.append([path, status])
            status, _ = http_json(f"{base}{url}", token="viewer-token")
            if path == admin_only:
                if status != 403:
                    viewer_exceptions.append([path, status, "expected 403 for admin-only audit"])
                admin_status, _ = http_json(f"{base}{url}", token="admin-token")
                if admin_status != 200:
                    viewer_exceptions.append([path, admin_status, "admin read failed"])
            elif status in (401, 403):
                viewer_exceptions.append([path, status])
        public = {
            path: http_json(f"{base}{path}")[0]
            for path in ["/api/health", "/api/auth-required", "/api/openapi.json", "/api/v1/presets"]
        }
        viewer_post = http_json(
            f"{base}/api/v1/experiments", "POST", {"name": "no", "model": "asm2d", "config": {}}, "viewer-token"
        )[0]
        unauth_post = http_json(
            f"{base}/api/v1/experiments", "POST", {"name": "no", "model": "asm2d", "config": {}}
        )[0]
        models_status = http_json(f"{base}/api/v1/ai/models", token="viewer-token")[0]
        status, metrics = http_json(f"{base}/api/metrics", token="viewer-token")
        metrics_text = metrics if isinstance(metrics, str) else str(metrics)
        legacy = {
            path: http_json(f"{base}{path}", token="admin-token")[0]
            for path in ["/api/v1/live", "/api/v1/legacy/live", "/api/v1/experiments/legacy"]
        }
        result = {
            "schema": "aquapilot.auth_probe.v2",
            "version": health.get("version"),
            "expected_version": args.expected_version,
            "openapi_paths": len(paths),
            "post_operations": post_ops,
            "read_paths_checked": len(READ_PATHS),
            "openapi_missing_read_paths": openapi_missing_reads,
            "unauth_read_401_all": not unauth_exceptions,
            "unauth_read_exceptions": unauth_exceptions,
            "viewer_read_ok_except_admin_audit": not viewer_exceptions,
            "viewer_read_exceptions": viewer_exceptions,
            "admin_only_endpoint": {
                "path": admin_only,
                "viewer_status": http_json(f"{base}{admin_only}", token="viewer-token")[0],
                "admin_status": http_json(f"{base}{admin_only}", token="admin-token")[0],
            },
            "public_get_status": public,
            "viewer_post_status": viewer_post,
            "unauth_post_status": unauth_post,
            "viewer_ai_models_status": models_status,
            "metrics_contains_version": str(health.get("version")) in metrics_text and status == 200,
            "legacy_status": legacy,
        }
        result["passed"] = bool(
            health.get("version") == args.expected_version
            and len(READ_PATHS) == 55
            and not openapi_missing_reads
            and not unauth_exceptions
            and not viewer_exceptions
            and viewer_post == 403
            and unauth_post == 401
            and models_status == 200
            and result["metrics_contains_version"]
            and all(code == 200 for code in public.values())
            and all(code == 404 for code in legacy.values())
        )
        if args.out:
            args.out.parent.mkdir(parents=True, exist_ok=True)
            args.out.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0 if result["passed"] else 1
    finally:
        stop_service(process, temp_dir)


if __name__ == "__main__":
    sys.exit(main())
