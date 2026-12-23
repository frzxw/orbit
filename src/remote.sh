# Invoked with validated positional arguments only. Keep auth and output on the host.
set -eu
umask 077
cd "$HOME" || exit 70
export PATH="$HOME/.local/bin:$HOME/.agy/bin:$PATH"
unset CODEX_HOME CODEX_INSTALL_DIR OPENAI_API_KEY CODEX_API_KEY CODEX_ACCESS_TOKEN \
    CLAUDE_CONFIG_DIR ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN CLAUDE_CODE_OAUTH_TOKEN \
    CLAUDE_CODE_USE_BEDROCK CLAUDE_CODE_USE_VERTEX CLAUDE_CODE_USE_FOUNDRY \
    GEMINI_API_KEY GOOGLE_API_KEY GOOGLE_APPLICATION_CREDENTIALS AGY_ADC_AUTH
action=$1
provider=$2
profile=$3
case "$provider" in
    codex) url=https://chatgpt.com/codex/install.sh; interpreter=sh ;;
    claude) url=https://claude.ai/install.sh; interpreter=bash ;;
    agy) url=https://antigravity.google/cli/install.sh; interpreter=bash ;;
    *) exit 70 ;;
esac
if ! command -v "$provider" >/dev/null; then
    [ "$action" = setup ] || [ "$action" = provision ] || exit 41
    command -v curl >/dev/null && command -v "$interpreter" >/dev/null || exit 43
    printf 'Installing %s from %s\n' "$provider" "$url"
    installer=$(mktemp) || exit 44
    trap 'rm -f "$installer"' EXIT
    curl --proto '=https' --proto-redir '=https' -fsSL --max-time 120 "$url" -o "$installer" || exit 44
    "$interpreter" "$installer" || exit 44
    rm -f "$installer"
    trap - EXIT
    command -v "$provider" >/dev/null || exit 44
fi
if [ "$action" = challenge ]; then
    action=browser
    manual=1
else
    manual=0
fi
if [ "$profile" != default ]; then
    dir="$HOME/.local/share/Orbit/profiles/$provider/profile-$profile"
    case "$action" in
        setup|login|pair|browser|provision) mkdir -p "$dir" || exit 45 ;;
    esac
    [ -d "$dir" ] || exit 42
    case "$provider" in
        codex) export CODEX_HOME="$dir" ;;
        claude) export CLAUDE_CONFIG_DIR="$dir" ;;
        agy) export HOME="$dir" XDG_CONFIG_HOME="$dir/.config" XDG_DATA_HOME="$dir/.local/share" ;;
    esac
fi
run_codex() {
    if [ "$profile" = default ]; then codex "$@"
    else codex -c 'cli_auth_credentials_store="file"' "$@"; fi
}
signed_in() {
    case "$provider" in
        codex) run_codex login status ;;
        claude)
            claude auth status || return 1
            # The CLI may report an account even after its access token expired.
            credentials="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/.credentials.json"
            if [ -f "$credentials" ] && command -v python3 >/dev/null; then
                python3 -I -c 'import json,sys,time
with open(sys.argv[1]) as f:
    expires=json.load(f).get("claudeAiOauth",{}).get("expiresAt")
sys.exit(1 if expires is not None and expires <= time.time()*1000 else 0)' "$credentials"
            fi ;;
        agy) agy login --status ;;
    esac
}
# Orbit reads the provider URL and displays any pairing challenge in its own window.
# Keep stdin open for the provider. A successful exit is followed by identity review.
if [ "$action" = provision ]; then
    if signed_in >/dev/null 2>&1; then exit 0; fi
    action=browser
fi
if [ "$action" = browser ]; then
    export BROWSER=/bin/true NO_COLOR=1 TERM=dumb
    if [ "$0" = ssh ]; then manual=1; fi
    case "$provider" in
        codex)
            if [ "$manual" = 1 ]; then run_codex login --device-auth
            else run_codex login; fi ;;
        claude) exec claude auth login ;;
        agy)
            if [ "$manual" = 1 ]; then exec agy login --no-browser
            else exec agy login; fi ;;
    esac
    exit $?
fi
if [ "$action" = identity ] || [ "$action" = quota ]; then
    command -v python3 >/dev/null || exit 47
    exec python3 -I - "$provider" "$action" <<'SESSION'
# READ_SESSION
SESSION
fi
if [ "$action" = login ] || [ "$action" = pair ] || ! signed_in >/dev/null 2>&1; then
    [ "$action" = setup ] || [ "$action" = login ] || [ "$action" = pair ] || exit 42
    # WSL owns the CLI and callback. Only the browser runs on Windows.
    if [ "$0" = wsl ] && [ -x /mnt/c/Windows/explorer.exe ]; then
        browser=$(mktemp -d) || exit 45
        trap 'rm -f "$browser/xdg-open"; rmdir "$browser"' EXIT
        cat > "$browser/xdg-open" <<'OPEN'
#!/bin/sh
case "$1" in
    https://claude.ai/*|https://claude.com/cai/oauth/*|https://platform.claude.com/*|https://auth.openai.com/*|https://accounts.google.com/*|https://antigravity.google/*)
        exec /mnt/c/Windows/explorer.exe "$1" ;;
    *) exit 1 ;;
esac
OPEN
        chmod 700 "$browser/xdg-open"
        export BROWSER="$browser/xdg-open" PATH="$browser:$PATH"
    fi
    case "$provider" in
        codex)
            if [ "$0" = wsl ] && [ "$action" != pair ]; then run_codex login || exit 42
            else run_codex login --device-auth || exit 42; fi ;;
        claude) claude auth login || exit 42 ;;
        agy)
            if [ "$0" = wsl ] && [ "$action" != pair ]; then agy login || exit 42
            else agy login --no-browser || exit 42; fi ;;
    esac
    signed_in >/dev/null 2>&1 || exit 42
fi
if [ "$action" = models ]; then
    if [ "$provider" = agy ]; then exec agy models; fi
    # Filter locally. Never send settings, credentials or full caches to the client.
    exec python3 -I - "$provider" <<'PYTHON'
import json, os, pathlib, sys
codex = sys.argv[1] == "codex"
key, default, file = ("CODEX_HOME", ".codex", "models_cache.json") if codex else ("CLAUDE_CONFIG_DIR", ".claude", "settings.json")
folder = pathlib.Path(os.getenv(key) or pathlib.Path.home() / default)
with (folder / file).open("rb") as stream:
    data = json.loads(stream.read(4 * 1024 * 1024))
for model in data.get("models" if codex else "availableModels", []):
    if codex:
        if model.get("visibility") != "list":
            continue
        model = model.get("slug")
    if isinstance(model, str) and model.isprintable() and len(model) <= 128:
        print(model, "model", sep="\t")
PYTHON
fi
if [ "$action" = open ]; then
    case "$provider" in
        codex) run_codex ;;
        claude) exec claude ;;
        agy) exec agy --no-server ;;
    esac
else
    # A forced SSH command returning zero is not proof of authentication.
    exit 46
fi
