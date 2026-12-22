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
    [ "$action" = setup ] || exit 41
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
if [ "$profile" != default ]; then
    dir="$HOME/.local/share/Orbit/profiles/$provider/profile-$profile"
    if [ "$action" = setup ]; then mkdir -p "$dir" || exit 45; fi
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
        claude) claude auth status ;;
        agy) agy login --status ;;
    esac
}
if ! signed_in >/dev/null 2>&1; then
    [ "$action" = setup ] || exit 42
    case "$provider" in
        codex) run_codex login --device-auth || exit 42 ;;
        claude) claude auth login || exit 42 ;;
        agy) agy login --no-browser || exit 42 ;;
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
