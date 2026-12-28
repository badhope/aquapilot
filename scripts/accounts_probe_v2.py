#!/usr/bin/env python3
"""Account registration/login and guest read-only boundary probe (v0.2.27+)."""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

from _harness import DEFAULT_RELEASE_BIN, http_json, start_service, stop_service, wait_health, workspace_version


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=DEFAULT_RELEASE_BIN)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--expected-version", default=workspace_version())
    args = parser.parse_args()

    binary = args.bin.resolve()
    env = {
        "AQUAPILOT_ACCOUNTS": "1",
        "AQUAPILOT_GUEST_READ": "1",
        "AQUAPILOT_REGISTRATION_ENABLED": "1",
        "AQUAPILOT_RATE_LIMIT_PER_MIN": "10000",
    }
    process, base, _, temp_dir = start_service(binary, env=env)
    try:
        health = wait_health(base, process)
        suffix = str(int(time.time() * 1000))[-10:]
        username = f"probe_{suffix}"
        email = f"probe_{suffix}@example.com"
        password = "ProbePass123!"

        result: dict[str, object] = {
            "version": health.get("version"),
            "expected_version": args.expected_version,
            "anonymous_auth_required": http_json(f"{base}/api/auth-required")[1],
            "anonymous_experiments_get": http_json(f"{base}/api/v1/experiments")[0],
            "anonymous_experiments_post": http_json(
                f"{base}/api/v1/experiments", "POST", {}, None
            )[0],
            "anonymous_ai_explain_post": http_json(
                f"{base}/api/v1/ai/explain",
                "POST",
                {"experiment_id": "00000000-0000-0000-0000-000000000000"},
                None,
            )[0],
        }
        invalid_status, invalid = http_json(
            f"{base}/api/v1/auth/register",
            "POST",
            {"username": "a b", "email": "bad", "password": "short"},
        )
        result["invalid_register"] = {
            "status": invalid_status,
            "errors": len(invalid.get("errors", [])) if isinstance(invalid, dict) else None,
        }
        reg_status, reg = http_json(
            f"{base}/api/v1/auth/register",
            "POST",
            {"username": username, "email": email.title(), "password": password},
        )
        body_text = json.dumps(reg, ensure_ascii=False) if isinstance(reg, dict) else str(reg)
        result["register"] = {
            "status": reg_status,
            "username": reg.get("user", {}).get("username") if isinstance(reg, dict) else None,
            "email": reg.get("user", {}).get("email") if isinstance(reg, dict) else None,
            "role": reg.get("user", {}).get("role") if isinstance(reg, dict) else None,
            "token_prefix": (reg.get("token", "")[:4] if isinstance(reg, dict) else None),
            "leaks_hash_or_password": ("argon2" in body_text) or (password in body_text),
        }
        token = reg.get("token", "") if isinstance(reg, dict) else ""
        dup_user_status, dup_user = http_json(
            f"{base}/api/v1/auth/register",
            "POST",
            {"username": username.upper(), "email": f"other_{suffix}@example.com", "password": password},
        )
        dup_email_status, dup_email = http_json(
            f"{base}/api/v1/auth/register",
            "POST",
            {"username": f"other_{suffix}", "email": email.upper(), "password": password},
        )
        result["duplicates"] = {
            "username_status": dup_user_status,
            "username_code": dup_user.get("code") if isinstance(dup_user, dict) else None,
            "email_status": dup_email_status,
            "email_code": dup_email.get("code") if isinstance(dup_email, dict) else None,
        }
        result["account_auth_required"] = http_json(f"{base}/api/auth-required", token=token)[1]
        result["account_me"] = http_json(f"{base}/api/v1/auth/me", token=token)
        result["account_ai_explain"] = http_json(
            f"{base}/api/v1/ai/explain",
            "POST",
            {"experiment_id": "00000000-0000-0000-0000-000000000000"},
            token,
        )[0]
        wrong_status, wrong = http_json(
            f"{base}/api/v1/auth/login", "POST", {"identifier": email, "password": "wrong-password"}
        )
        result["wrong_login"] = {
            "status": wrong_status,
            "code": wrong.get("code") if isinstance(wrong, dict) else None,
        }
        login_status, login = http_json(
            f"{base}/api/v1/auth/login", "POST", {"identifier": email.upper(), "password": password}
        )
        second = login.get("token", "") if isinstance(login, dict) else ""
        result["login"] = {"status": login_status, "token_differs": bool(second and second != token)}
        logout_status, logout = http_json(f"{base}/api/v1/auth/logout", "POST", None, second)
        result["logout"] = {
            "status": logout_status,
            "revoked": logout.get("revoked") if isinstance(logout, dict) else None,
            "after_role": http_json(f"{base}/api/auth-required", token=second)[1].get("role")
            if isinstance(http_json(f"{base}/api/auth-required", token=second)[1], dict)
            else None,
            "other_session_me": http_json(f"{base}/api/v1/auth/me", token=token)[0],
        }
        openapi_status, openapi = http_json(f"{base}/api/openapi.json")
        paths = openapi.get("paths", {}) if isinstance(openapi, dict) else {}
        result["openapi"] = {
            "status": openapi_status,
            "paths_present": all(
                f"/api/v1/auth/{name}" in paths for name in ("register", "login", "me", "logout")
            ),
            "register_security": paths.get("/api/v1/auth/register", {}).get("post", {}).get("security"),
            "login_security": paths.get("/api/v1/auth/login", {}).get("post", {}).get("security"),
        }

        closed_process, closed_base, _, closed_tmp = start_service(
            binary,
            env={
                "AQUAPILOT_ACCOUNTS": "1",
                "AQUAPILOT_GUEST_READ": "1",
                "AQUAPILOT_REGISTRATION_ENABLED": "0",
                "AQUAPILOT_RATE_LIMIT_PER_MIN": "10000",
            },
        )
        try:
            wait_health(closed_base, closed_process)
            closed_status, closed = http_json(
                f"{closed_base}/api/v1/auth/register",
                "POST",
                {"username": f"closed_{suffix}", "email": f"closed_{suffix}@example.com", "password": password},
            )
            result["registration_disabled"] = {
                "status": closed_status,
                "code": closed.get("code") if isinstance(closed, dict) else None,
                "guest_read": http_json(f"{closed_base}/api/v1/experiments")[0],
            }
        finally:
            stop_service(closed_process, closed_tmp)

        result["passed"] = bool(
            health.get("version") == args.expected_version
            and result["anonymous_auth_required"].get("role") == "guest"  # type: ignore[union-attr]
            and result["anonymous_auth_required"].get("accounts_enabled") is True  # type: ignore[union-attr]
            and result["anonymous_auth_required"].get("guest_read") is True  # type: ignore[union-attr]
            and result["anonymous_experiments_get"] == 200
            and result["anonymous_experiments_post"] == 401
            and result["anonymous_ai_explain_post"] == 401
            and result["invalid_register"] == {"status": 422, "errors": 3}
            and result["register"]["status"] == 201  # type: ignore[index]
            and result["register"]["role"] == "operator"  # type: ignore[index]
            and result["register"]["leaks_hash_or_password"] is False  # type: ignore[index]
            and result["duplicates"] == {  # type: ignore[comparison-overlap]
                "username_status": 409,
                "username_code": "USERNAME_TAKEN",
                "email_status": 409,
                "email_code": "EMAIL_TAKEN",
            }
            and result["account_auth_required"].get("role") == "operator"  # type: ignore[union-attr]
            and result["account_auth_required"].get("user", {}).get("username") == username  # type: ignore[union-attr]
            and result["account_me"][0] == 200  # type: ignore[index]
            and result["account_ai_explain"] == 404
            and result["wrong_login"] == {"status": 401, "code": "INVALID_CREDENTIALS"}
            and result["login"] == {"status": 200, "token_differs": True}
            and result["logout"] == {  # type: ignore[comparison-overlap]
                "status": 200,
                "revoked": True,
                "after_role": "guest",
                "other_session_me": 200,
            }
            and result["openapi"]["paths_present"] is True  # type: ignore[index]
            and result["openapi"]["register_security"] == []  # type: ignore[index]
            and result["openapi"]["login_security"] == []  # type: ignore[index]
            and result["registration_disabled"] == {  # type: ignore[comparison-overlap]
                "status": 403,
                "code": "REGISTRATION_DISABLED",
                "guest_read": 200,
            }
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
