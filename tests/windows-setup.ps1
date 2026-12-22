# Run with fictional CLI files in an isolated process.
$ErrorActionPreference = 'Stop'
$root = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$originalHome = $env:USERPROFILE
$originalData = $env:LOCALAPPDATA
try {
    $env:LOCALAPPDATA = $root
    $env:USERPROFILE = $root
    $setup = Join-Path (Split-Path $PSScriptRoot) 'scripts/setup.ps1'
    New-Item -ItemType Directory "$root\.codex","$root\.claude","$root\.gemini\antigravity-cli" | Out-Null
    $body = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"email":"test@example.com"}'))
    @{tokens=@{id_token="test.$body.test";access_token='sample';account_id='work';refresh_token='omit'}}|ConvertTo-Json|Set-Content "$root\.codex\auth.json"
    & $setup -Provider Codex -Slot 1
    & $setup -Provider Codex
    '{"oauthAccount":{"emailAddress":"test@example.com"}}' | Set-Content "$root\.claude.json"
    '{"claudeAiOauth":{"accessToken":"sample","expiresAt":5000000000000}}' | Set-Content "$root\.claude\.credentials.json"
    & $setup -Provider Claude
    '{"id_token_email":"test@example.com"}' | Set-Content "$root\.gemini\antigravity-cli\antigravity-oauth-token"
    & $setup -Provider Antigravity
    $bytes = [IO.File]::ReadAllBytes("$root\QuotaIsland\profiles.dpapi")
    $text = [Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect($bytes,$null,'CurrentUser'))
    $data = $text | ConvertFrom-Json
    if ($data.Count -ne 6 -or $text.Contains('omit') -or $data[0].account -ne 'work' -or $data[4].access -ne 'sample' -or $data[5].email -ne 'test@example.com') { throw 'Unexpected profiles' }
    'Profile setup passed'
} finally {
    $env:USERPROFILE = $originalHome
    $env:LOCALAPPDATA = $originalData
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse }
}
