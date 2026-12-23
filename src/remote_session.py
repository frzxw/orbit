"""Run only on the selected Linux host. Return a restricted, credential-free snapshot."""
import base64
import http.client
import json
import os
from pathlib import Path
import subprocess
import sys
import time


def read(path):
    with path.open("rb") as stream:
        return json.loads(stream.read(4 * 1024 * 1024))


def usage(host, path, token, headers):
    if not token:
        raise ValueError
    conn = http.client.HTTPSConnection(host, timeout=20)
    headers.update(Authorization="Bearer " + token, Accept="application/json")
    conn.request("GET", path, headers=headers)
    response = conn.getresponse()
    if response.status == 429:
        print(json.dumps({"retry": response.getheader("Retry-After", "")[:128]}))
        sys.exit()
    if response.status in (401, 403):
        sys.exit(42)
    if response.status != 200:
        sys.exit(48)
    return json.loads(response.read(1024 * 1024))


def select(item, *keys):
    return {k: item[k] for k in keys if isinstance(item.get(k), (int, float, str, bool))}


def snapshot(provider, quota):
    home = Path.home()
    if provider == "claude":
        folder = Path(os.getenv("CLAUDE_CONFIG_DIR") or home / ".claude")
        auth = read(folder / ".credentials.json")["claudeAiOauth"]
        if auth.get("expiresAt", 0) <= time.time() * 1000:
            sys.exit(42)
        config = (folder if os.getenv("CLAUDE_CONFIG_DIR") else home) / ".claude.json"
        result = {"email": read(config)["oauthAccount"]["emailAddress"],
                  "plan": auth.get("subscriptionType")}
        if quota:
            raw = usage("api.anthropic.com", "/api/oauth/usage", auth["accessToken"],
                        {"anthropic-beta": "oauth-2025-04-20"})
            result["usage"] = {k: select(raw.get(k) or {}, "utilization", "used_percentage", "resets_at")
                               for k in ("five_hour", "seven_day")}
    elif provider == "codex":
        folder = Path(os.getenv("CODEX_HOME") or home / ".codex")
        tokens = read(folder / "auth.json")["tokens"]
        payload = tokens["id_token"].split(".")[1]
        info = json.loads(base64.urlsafe_b64decode(payload + "==="))
        result = {"email": info["email"], "account": tokens["account_id"]}
        if quota:
            raw = usage("chatgpt.com", "/backend-api/wham/usage", tokens["access_token"],
                        {"ChatGPT-Account-Id": result["account"]})
            result["plan"] = raw.get("plan_type")
            result["usage"] = {"rate_limit": {
                k: select(raw["rate_limit"].get(k) or {}, "used_percent", "reset_at", "limit_window_seconds")
                for k in ("primary_window", "secondary_window")}}
    else:
        path = home / ".gemini/antigravity-cli/antigravity-oauth-token"
        result = {"email": read(path)["id_token_email"]}
        if quota:
            raw = json.loads(subprocess.check_output(["agy", "usage", "--json"], timeout=25))
            if read(path)["id_token_email"] != result["email"]:
                sys.exit(42)
            data = raw["command"]["data"]
            result["plan"] = data.get("plan")
            buckets = [select(b, "id", "disabled", "remaining_fraction", "reset_time")
                       for g in data["groups"] for b in g["buckets"]
                       if b["id"] in ("gemini-5h", "gemini-weekly")]
            result["usage"] = {"command": {"data": {"groups": [{"buckets": buckets}]}}}
    if not isinstance(result.get("plan"), str):
        result.pop("plan", None)
    return result


try:
    print(json.dumps(snapshot(sys.argv[1], sys.argv[2] == "quota"), allow_nan=False))
except (OSError, http.client.HTTPException, subprocess.SubprocessError) as error:
    sys.exit(42 if isinstance(error, FileNotFoundError) else 48)
except (KeyError, ValueError, TypeError, IndexError):
    sys.exit(42)
