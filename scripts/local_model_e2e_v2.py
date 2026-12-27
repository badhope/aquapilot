#!/usr/bin/env python3
"""End-to-end local OpenAI-compatible model contract test with a loopback mock.

No real model weights are needed: the mock verifies URL normalization,
no-API-key local wiring, /models auto-discovery, /chat/completions payload,
AI explanation flow and request headers.
"""

from __future__ import annotations

import argparse
import http.server
import json
import socketserver
import sys
import threading
import time
from pathlib import Path

from _harness import (
    DEFAULT_RELEASE_BIN,
    ROOT,
    http_json,
    start_service,
    stop_service,
    wait_health,
    workspace_version,
)


class MockOpenAIHandler(http.server.BaseHTTPRequestHandler):
    seen: list[dict] = []

    def log_message(self, *args) -> None:  # noqa: D401 - silence test server
        return

    def _json(self, payload: dict) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:  # noqa: N802 - http.server API
        self.seen.append({"method": "GET", "path": self.path, "auth": self.headers.get("Authorization")})
        if self.path == "/v1/models":
            # Embedding model intentionally listed first: auto-discovery must
            # skip obvious non-chat models and select a chat model.
            self._json(
                {
                    "object": "list",
                    "data": [
                        {"id": "nomic-embed-text:latest"},
                        {"id": "qwen2.5:7b"},
                        {"id": "llama3.2:3b"},
                    ],
                }
            )
        else:
            self.send_error(404)

    def do_POST(self) -> None:  # noqa: N802 - http.server API
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length).decode("utf-8", "replace")
        try:
            body = json.loads(raw)
        except json.JSONDecodeError:
            body = {}
        self.seen.append(
            {
                "method": "POST",
                "path": self.path,
                "auth": self.headers.get("Authorization"),
                "body": body,
            }
        )
        if self.path == "/v1/chat/completions":
            self._json({"choices": [{"message": {"content": "本地模型回答：先处理 TP 并复核曝气与碳源投加。"}}]})
        else:
            self.send_error(404)


class ReusableTCPServer(socketserver.TCPServer):
    allow_reuse_address = True


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=DEFAULT_RELEASE_BIN)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--expected-version", default=workspace_version())
    args = parser.parse_args()

    MockOpenAIHandler.seen = []
    server = ReusableTCPServer(("127.0.0.1", 0), MockOpenAIHandler)
    mock_port = server.server_address[1]
    mock_thread = threading.Thread(target=server.serve_forever, daemon=True)
    mock_thread.start()

    fixture = json.loads((ROOT / "rust-v2" / "fixtures" / "a2o-asm2d.json").read_text(encoding="utf-8"))
    process, base, _, temp_dir = start_service(
        args.bin.resolve(),
        env={
            "AQUAPILOT_LOCAL_MODEL_URL": f"http://127.0.0.1:{mock_port}",  # bare URL, must normalize to /v1
            "AQUAPILOT_LOCAL_MODEL_TIMEOUT_SECONDS": "15",
        },
    )
    try:
        health = wait_health(base, process)
        status, ai_status = http_json(f"{base}/api/v1/ai/status")
        models_code, ai_models = http_json(f"{base}/api/v1/ai/models")
        assert status == 200 and isinstance(ai_status, dict), ai_status
        assert models_code == 200 and isinstance(ai_models, dict), ai_models
        submit_status, submitted = http_json(
            f"{base}/api/v1/experiments",
            "POST",
            {
                "name": "local-model-e2e",
                "model": "asm2d",
                "config": fixture,
                "duration_min": 60,
                "dt_min": 1,
                "sample_every_min": 30,
            },
        )
        if submit_status != 202 or not isinstance(submitted, dict):
            raise RuntimeError(f"experiment submit failed: {submit_status} {submitted!r}")
        experiment_id = submitted["id"]
        terminal: dict | None = None
        for _ in range(200):
            time.sleep(0.25)
            _, detail = http_json(f"{base}/api/v1/experiments/{experiment_id}")
            if isinstance(detail, dict) and detail.get("status") in ("succeeded", "failed", "cancelled"):
                terminal = detail
                break
        if not terminal or terminal.get("status") != "succeeded":
            raise RuntimeError(f"experiment did not succeed: {terminal!r}")
        explain_status, explain = http_json(
            f"{base}/api/v1/ai/explain",
            "POST",
            {"experiment_id": experiment_id, "question": "本地模型先看什么？"},
        )
        assert explain_status == 200 and isinstance(explain, dict), explain
        seen = list(MockOpenAIHandler.seen)
        chat_requests = [item for item in seen if item["method"] == "POST" and item["path"] == "/v1/chat/completions"]
        model_requests = [item for item in seen if item["method"] == "GET" and item["path"] == "/v1/models"]
        evidence = {
            "schema": "aquapilot.local_model_e2e.v2",
            "version": health.get("version"),
            "expected_version": args.expected_version,
            "health_version_ok": health.get("version") == args.expected_version,
            "ai_status": ai_status,
            "ai_models": ai_models,
            "experiment": {"id": experiment_id, "status": terminal["status"]},
            "explain": {
                key: explain.get(key)
                for key in ("provider", "provider_kind", "local", "model", "degraded", "provider_error", "answer")
            },
            "mock_server_requests": {
                "total": len(seen),
                "get_models": len(model_requests),
                "post_chat": len(chat_requests),
                "authorization_headers_present": sum(1 for item in seen if item.get("auth")),
                "chat_models": [item["body"].get("model") for item in chat_requests],
                "chat_stream_flags": [item["body"].get("stream") for item in chat_requests],
                "chat_max_tokens": [item["body"].get("max_tokens") for item in chat_requests],
            },
        }
        evidence["passed"] = bool(
            evidence["health_version_ok"]
            and ai_status.get("provider") == "local-openai-compatible"
            and ai_status.get("provider_kind") == "local_model"
            and ai_status.get("model_auto") is True
            and ai_status.get("local_model_configured") is True
            and ai_status.get("api_key_configured") is False
            and ai_status.get("api_key_required") is False
            and str(ai_status.get("endpoint", "")).endswith("/v1")
            and ai_models.get("configured") is True
            and ai_models.get("local") is True
            and ai_models.get("reachable") is True
            and ai_models.get("models") == ["nomic-embed-text:latest", "qwen2.5:7b", "llama3.2:3b"]
            and ai_models.get("recommended_model") == "qwen2.5:7b"
            and explain.get("provider_kind") == "local_model"
            and explain.get("local") is True
            and explain.get("model") == "qwen2.5:7b"
            and explain.get("degraded") is False
            and explain.get("provider_error") is None
            and "本地模型回答" in str(explain.get("answer", ""))
            and len(chat_requests) == 1
            and evidence["mock_server_requests"]["authorization_headers_present"] == 0
            and evidence["mock_server_requests"]["chat_models"] == ["qwen2.5:7b"]
            and evidence["mock_server_requests"]["chat_stream_flags"] == [False]
            and evidence["mock_server_requests"]["chat_max_tokens"] == [512]
        )
        if args.out:
            args.out.parent.mkdir(parents=True, exist_ok=True)
            args.out.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        summary = {
            "passed": evidence["passed"],
            "version": evidence["version"],
            "endpoint": ai_status.get("endpoint"),
            "model": explain.get("model"),
            "degraded": explain.get("degraded"),
            "requests": evidence["mock_server_requests"],
        }
        print(json.dumps(summary, ensure_ascii=False, indent=2))
        return 0 if evidence["passed"] else 1
    finally:
        stop_service(process, temp_dir)
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    sys.exit(main())
