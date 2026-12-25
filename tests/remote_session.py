"""Exercise the embedded host script with disposable sessions and no network."""
import base64
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().parents[1] / "src" / "remote_session.py"


class SessionTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name)
        env = patch.dict(os.environ, {"HOME": temp.name}, clear=True)
        env.start()
        self.addCleanup(env.stop)

    def write(self, filename, data):
        path = self.home / filename
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(data), encoding="utf-8")

    def snapshot(self, provider, status=200, body=None):
        with patch.object(sys, "argv", [str(SCRIPT), provider, "quota"]), \
                patch("http.client.HTTPSConnection") as client, patch("builtins.print") as output:
            response = client.return_value.getresponse.return_value
            response.status = status
            response.read.return_value = json.dumps(body).encode()
            response.getheader.return_value = "1800"
            try:
                runpy.run_path(str(SCRIPT))
            except SystemExit as error:
                if error.code is not None:
                    raise
            output.assert_called_once()
            result = output.call_args.args[0]
            self.assertNotIn("SECRET", result)
            return json.loads(result)

    def test_macos_reads_the_keychain_and_its_own_cursor_path(self):
        profile = str(self.home / "work")
        self.write("work/.claude.json", {"oauthAccount": {"emailAddress": "a@example.org"}})
        self.write(".cursor/auth.json", {"accessToken": "x.e30.SECRET"})
        self.write(".cursor/cli-config.json", {"authInfo": {"email": "c@example.org"}})
        login = {"claudeAiOauth": {"accessToken": "SECRET", "expiresAt": 9999999999999}}
        found = subprocess.CompletedProcess([], 0, json.dumps(login).encode())
        with patch.object(sys, "platform", "darwin"), \
                patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": profile}), \
                patch("subprocess.run", return_value=found) as run:
            self.assertEqual(self.snapshot("claude", body={})["email"], "a@example.org")
            service = run.call_args.args[0][3]
            suffix = hashlib.sha256(profile.encode()).hexdigest()[:8]
            self.assertEqual(service, "Claude Code-credentials-" + suffix)
            with patch.object(sys, "argv", [str(SCRIPT), "cursor", "identity"]), \
                    patch("builtins.print") as output:
                runpy.run_path(str(SCRIPT))
            self.assertEqual(json.loads(output.call_args.args[0]), {"email": "c@example.org"})

    def test_claude_expiry_quota_and_cooldown(self):
        self.write(".claude.json", {"oauthAccount": {"emailAddress": "a@example.org"}})
        for expiry in (1, 9999999999999):
            self.write(".claude/.credentials.json", {"claudeAiOauth": {
                "accessToken": "SECRET", "expiresAt": expiry, "subscriptionType": "pro"}})
            if expiry == 1:
                with self.assertRaises(SystemExit) as error:
                    self.snapshot("claude")
                self.assertEqual(error.exception.code, 42)
        self.assertEqual(self.snapshot("claude", 429), {"retry": "1800"})
        raw = self.snapshot("claude", body={"five_hour": {"utilization": 17, "extra": "SECRET"}})
        self.assertEqual(raw["usage"]["five_hour"], {"utilization": 17})
        self.assertEqual(raw["plan"], "pro")

    def test_codex_workspace_and_rejected_login(self):
        payload = base64.urlsafe_b64encode(b'{"email":"a@example.org"}').decode()
        self.write(".codex/auth.json", {"tokens": {"account_id": "one",
                   "id_token": f"x.{payload}.y", "access_token": "SECRET"}})
        raw = self.snapshot("codex", body={"rate_limit": {"primary_window": {"used_percent": 4}}})
        self.assertEqual(raw["account"], "one")
        self.assertEqual(raw["usage"]["rate_limit"]["primary_window"], {"used_percent": 4})
        with self.assertRaises(SystemExit) as error:
            self.snapshot("codex", 401)
        self.assertEqual(error.exception.code, 42)

    def test_antigravity_filters_usage(self):
        self.write(".gemini/antigravity-cli/antigravity-oauth-token", {
            "id_token_email": "a@example.org", "token": "SECRET"})
        group = {"buckets": [{"id": "gemini-5h", "remaining_fraction": 0.8}, {"id": "SECRET"}]}
        data = {"command": {"data": {"groups": [group]}}}
        with patch("subprocess.check_output", return_value=json.dumps(data)) as cli:
            raw = self.snapshot("agy")
            cli.assert_called_once_with(("agy", "usage", "--json"), timeout=25)
        self.assertEqual(len(raw["usage"]["command"]["data"]["groups"][0]["buckets"]), 1)

    def test_antigravity_prefers_the_renamed_token_file(self):
        folder = ".gemini/antigravity-cli/antigravity-oauth-token"
        self.write(folder, {"id_token_email": "old@example.org"})
        self.write(folder + "-unified", {"id_token_email": "new@example.org"})
        data = {"command": {"data": {"groups": []}}}
        with patch("subprocess.check_output", return_value=json.dumps(data)):
            self.assertEqual(self.snapshot("agy")["email"], "new@example.org")

    def test_grok_prefers_xai_and_checks_the_cursor_identity(self):
        cursor = {"key": "SECRET", "user_id": "u1"}
        self.write(".grok/auth.json", {"cursor::a": cursor, "https://auth.x.ai::b": {
            "key": "SECRET", "email": "x@example.org"}})
        raw = self.snapshot("grok", body={"config": {
            "creditUsagePercent": 10, "used": {"val": "25"}, "monthlyLimit": {"val": 100}, "note": "SECRET"}})
        self.assertEqual(raw["email"], "x@example.org")
        self.assertEqual(raw["usage"], {"creditUsagePercent": 10, "used": {"val": "25"},
                                        "monthlyLimit": {"val": 100}})
        self.write(".grok/auth.json", {"cursor::a": cursor})
        self.write(".cursor/cli-config.json", {"authInfo": {"authId": "u2", "email": "c@example.org"}})
        with self.assertRaises(SystemExit) as error:
            self.snapshot("grok")
        self.assertEqual(error.exception.code, 42)

    def test_cursor_returns_only_the_pool(self):
        claims = base64.urlsafe_b64encode(b'{"sub":"auth0|u"}').decode()
        self.write(".config/cursor/auth.json", {"accessToken": f"x.{claims}.SECRET"})
        self.write(".cursor/cli-config.json", {"authInfo": {"email": "c@example.org"}})
        raw = self.snapshot("cursor", body={"membershipType": "pro", "team": "SECRET",
                                            "individualUsage": {"plan": {"totalPercentUsed": 40}}})
        self.assertEqual(raw["usage"], {"membershipType": "pro", "individualUsage": {
            "plan": {"totalPercentUsed": 40}}})


if __name__ == "__main__":
    unittest.main()
