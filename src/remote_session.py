"""Run only on the selected host. Print a restricted, credential-free snapshot."""
import base64
import hashlib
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


def claims(token):
    return json.loads(base64.urlsafe_b64decode(token.split(".")[1] + "==="))


def usage(host, path, headers):
    conn = http.client.HTTPSConnection(host, timeout=20)
    conn.request("GET", path, headers={"Accept": "application/json", **headers})
    response = conn.getresponse()
    if response.status == 429:
        print(json.dumps({"retry": response.getheader("Retry-After", "")[:128]}))
        sys.exit()
    if response.status in (401, 403):
        sys.exit(42)
    if response.status != 200:
        sys.exit(48)
    return json.loads(response.read(1024 * 1024))


def bearer(token):
    if not token:
        raise ValueError
    return {"Authorization": "Bearer " + token}


def command(*args):
    return json.loads(subprocess.check_output(args, timeout=25))


def select(item, *keys):
    item = item or {}
    return {k: item[k] for k in keys if isinstance(item.get(k), (int, float, str, bool))}


def claude_auth(folder, custom):
    """macOS keeps the login in the Keychain and writes the file only when that fails."""
    if sys.platform == "darwin":
        service = "Claude Code-credentials"
        if custom:
            service += "-" + hashlib.sha256(custom.encode()).hexdigest()[:8]
        found = subprocess.run(["security", "find-generic-password", "-s", service, "-w"],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=20)
        if found.returncode == 0:
            return json.loads(found.stdout)
    return read(folder / ".credentials.json")


def claude(home, quota):
    custom = os.getenv("CLAUDE_CONFIG_DIR")
    folder = Path(custom or home / ".claude")
    auth = claude_auth(folder, custom)["claudeAiOauth"]
    if auth.get("expiresAt", 0) <= time.time() * 1000:
        sys.exit(42)
    config = read((folder if custom else home) / ".claude.json")
    result = {"email": config["oauthAccount"]["emailAddress"], "plan": auth.get("subscriptionType")}
    if quota:
        raw = usage("api.anthropic.com", "/api/oauth/usage",
                    {**bearer(auth["accessToken"]), "anthropic-beta": "oauth-2025-04-20"})
        result["usage"] = {k: select(raw.get(k), "utilization", "used_percentage", "resets_at")
                           for k in ("five_hour", "seven_day")}
    return result


def codex(home, quota):
    tokens = read(Path(os.getenv("CODEX_HOME") or home / ".codex") / "auth.json")["tokens"]
    result = {"email": claims(tokens["id_token"])["email"], "account": tokens["account_id"]}
    if quota:
        raw = usage("chatgpt.com", "/backend-api/wham/usage",
                    {**bearer(tokens["access_token"]), "ChatGPT-Account-Id": result["account"]})
        limits = raw.get("rate_limit") or {}
        result["plan"] = raw.get("plan_type")
        result["usage"] = {"rate_limit": {
            k: select(limits.get(k), "used_percent", "reset_at", "limit_window_seconds")
            for k in ("primary_window", "secondary_window")}}
    return result


def agy(home, quota):
    folder = home / ".gemini/antigravity-cli"

    def email():
        path = folder / "antigravity-oauth-token-unified"
        return read(path if path.exists() else folder / "antigravity-oauth-token")["id_token_email"]

    result = {"email": email()}
    if quota:
        data = command("agy", "usage", "--json")["command"]["data"]
        if email() != result["email"]:
            sys.exit(42)
        result["plan"] = data.get("plan")
        buckets = [select(b, "id", "disabled", "remaining_fraction", "reset_time")
                   for g in data["groups"] for b in g["buckets"]
                   if b["id"] in ("gemini-5h", "gemini-weekly")]
        result["usage"] = {"command": {"data": {"groups": [{"buckets": buckets}]}}}
    return result


def grok(home, quota):
    auth = read(Path(os.getenv("GROK_HOME") or home / ".grok") / "auth.json")
    entries = [(k, v) for k, v in auth.items() if isinstance(v, dict) and v.get("key")]
    # The xAI billing API rejects a login issued by Cursor.
    entries.sort(key=lambda item: not item[0].startswith("https://auth.x.ai"))
    name, entry = entries[0]
    email = entry.get("email")
    if not email:
        info = read(home / ".cursor/cli-config.json")["authInfo"]
        if info["authId"] != entry["user_id"]:
            sys.exit(42)
        email = info["email"]
    result = {"email": email}
    if quota and name.startswith("cursor"):
        raw = command("grok", "usage", "--json")
        result["usage"] = select(raw, "usedPercent", "period", "plan", "resetsAt")
    elif quota:
        headers = {**bearer(entry["key"]), "X-XAI-Token-Auth": "xai-grok-cli"}
        if entry.get("user_id"):
            headers["x-userid"] = entry["user_id"]
        raw = usage("cli-chat-proxy.grok.com", "/v1/billing?format=credits", headers)
        raw = raw.get("config", raw)
        result["usage"] = {
            **select(raw, "creditUsagePercent", "billingPeriodEnd"),
            "used": select(raw.get("used"), "val"),
            "monthlyLimit": select(raw.get("monthlyLimit"), "val"),
        }
        end = select(raw.get("currentPeriod"), "end")
        if end:
            result["usage"]["currentPeriod"] = end
    return result


def cursor(home, quota):
    if sys.platform == "darwin":
        path = home / ".cursor/auth.json"
    else:
        path = Path(os.getenv("XDG_CONFIG_HOME") or home / ".config") / "cursor/auth.json"
    token = read(path)["accessToken"]
    result = {"email": read(home / ".cursor/cli-config.json")["authInfo"]["email"]}
    if quota:
        subject = claims(token)["sub"].replace("|", "%7C")
        raw = usage("cursor.com", "/api/usage-summary", {
            "Cookie": "WorkosCursorSessionToken=" + subject + "%3A%3A" + token,
            "Origin": "https://cursor.com", "Referer": "https://cursor.com/dashboard"})
        pool = (raw.get("individualUsage") or {}).get("plan")
        result["usage"] = {
            **select(raw, "membershipType", "billingCycleEnd"),
            "individualUsage": {"plan": select(pool, "totalPercentUsed", "apiPercentUsed", "used", "limit")},
        }
    return result


try:
    provider = {"claude": claude, "codex": codex, "agy": agy, "grok": grok, "cursor": cursor}[sys.argv[1]]
    snapshot = provider(Path.home(), sys.argv[2] == "quota")
    print(json.dumps(snapshot, allow_nan=False))
except FileNotFoundError:
    sys.exit(42)
except (OSError, http.client.HTTPException, subprocess.SubprocessError):
    sys.exit(48)
except (KeyError, ValueError, TypeError, IndexError, AttributeError):
    sys.exit(42)
