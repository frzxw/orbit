# Invoked with validated positional arguments only. Credentials stay on the host.
set -eu
umask 077
cd "$HOME" || exit 70
export PATH="$HOME/.local/bin:$HOME/.agy/bin:$HOME/.grok/bin:$PATH"
unset CODEX_HOME CODEX_INSTALL_DIR OPENAI_API_KEY CODEX_API_KEY CODEX_ACCESS_TOKEN \
    CLAUDE_CONFIG_DIR ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN CLAUDE_CODE_OAUTH_TOKEN \
    CLAUDE_CODE_USE_BEDROCK CLAUDE_CODE_USE_VERTEX CLAUDE_CODE_USE_FOUNDRY \
    GEMINI_API_KEY GOOGLE_API_KEY GOOGLE_APPLICATION_CREDENTIALS AGY_ADC_AUTH \
    GROK_HOME XAI_API_KEY CURSOR_API_KEY
action=$1
provider=$2
profile=$3
bin=$provider
url=
case "$provider" in
    codex) url=https://chatgpt.com/codex/install.sh; interpreter=sh ;;
    claude) url=https://claude.ai/install.sh; interpreter=bash ;;
    agy) url=https://antigravity.google/cli/install.sh; interpreter=bash ;;
    grok) ;;
    cursor) bin=cursor-agent ;;
    *) exit 70 ;;
esac
case "$action" in
    # Linking needs it afterwards, so stop before anything is installed or signed in.
    browser|provision) command -v python3 >/dev/null || exit 47 ;;
esac
if ! command -v "$bin" >/dev/null; then
    # nvm, Homebrew and similar tools add their directory in the login shell only.
    extra=$("${SHELL:-/bin/sh}" -lic 'printf "\n%s\n" "$PATH"' 2>/dev/null </dev/null | tail -n 1) || extra=
    export PATH="$PATH${extra:+:$extra}"
fi
if ! command -v "$bin" >/dev/null; then
    case "$action" in
        identity|quota) ;;
        browser|provision)
            [ -n "$url" ] || exit 41
            command -v curl >/dev/null && command -v "$interpreter" >/dev/null || exit 43
            installer=$(mktemp) || exit 44
            trap 'rm -f "$installer"' EXIT
            curl --proto '=https' --proto-redir '=https' -fsSL --max-time 120 "$url" -o "$installer" || exit 44
            "$interpreter" "$installer" </dev/null || exit 44
            rm -f "$installer"
            trap - EXIT
            command -v "$bin" >/dev/null || exit 44 ;;
        *) exit 41 ;;
    esac
fi
if [ "$profile" != default ]; then
    # The Cursor CLI has one login per user.
    [ "$provider" != cursor ] || exit 45
    dir="$HOME/.local/share/Orbit/profiles/$provider/profile-$profile"
    case "$action" in
        browser|provision) mkdir -p "$dir" || exit 45 ;;
    esac
    [ -d "$dir" ] || exit 42
    case "$provider" in
        codex) export CODEX_HOME="$dir" ;;
        claude) export CLAUDE_CONFIG_DIR="$dir" ;;
        grok) export GROK_HOME="$dir" ;;
        agy) export HOME="$dir" XDG_CONFIG_HOME="$dir/.config" XDG_DATA_HOME="$dir/.local/share" ;;
    esac
fi
run_codex() {
    if [ "$profile" = default ]; then codex "$@"
    else codex -c 'cli_auth_credentials_store="file"' "$@"; fi
}
session() {
    command -v python3 >/dev/null || return 47
    python3 -I - "$provider" "$1" <<'SESSION'
# READ_SESSION
SESSION
}
case "$action" in
    identity|quota)
        session "$action" ;;
    browser|provision)
        # Orbit shows the provider link and code in its own window and opens the browser itself.
        # Provision keeps a login that already works, so it never replaces one.
        if [ "$action" = provision ] && session identity >/dev/null 2>&1; then exit 0; fi
        export BROWSER=/bin/true NO_OPEN_BROWSER=1 NO_COLOR=1 TERM=dumb
        case "$provider" in
            codex)
                # A loopback callback cannot reach an SSH host.
                if [ "$0" = ssh ]; then run_codex login --device-auth
                else run_codex login; fi ;;
            claude) claude auth login ;;
            agy)
                if [ "$0" = ssh ]; then agy login --no-browser
                else agy login; fi ;;
            grok) grok login --device-auth ;;
            cursor) cursor-agent login ;;
        esac ;;
    models)
        case "$provider" in
            agy) agy models ;;
            codex|claude)
                command -v python3 >/dev/null || exit 47
                # Filter here. Settings and caches never leave the host.
                python3 -I - "$provider" <<'PYTHON'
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
                ;;
            *) exit 70 ;;
        esac ;;
    open)
        case "$provider" in
            codex) run_codex ;;
            claude) claude ;;
            agy) agy --no-server ;;
            grok) grok ;;
            cursor) cursor-agent ;;
        esac ;;
    *) exit 70 ;;
esac
