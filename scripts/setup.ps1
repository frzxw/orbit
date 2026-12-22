# Link one Windows CLI account. Only store the fields needed for usage checks.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Codex','Claude','Antigravity')][string]$Provider,
    [ValidateRange(1,4)][int]$Slot,
    [string]$CodexHome = "$env:USERPROFILE\.codex"
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$dir = Join-Path $env:LOCALAPPDATA 'QuotaIsland'
$file = Join-Path $dir 'profiles.dpapi'
$scope = [Security.Cryptography.DataProtectionScope]::CurrentUser
[void][IO.Directory]::CreateDirectory($dir)
$lock = [IO.File]::Open("$file.lock", 'OpenOrCreate', 'ReadWrite', 'None')
try {
    $existing = Test-Path -LiteralPath $file
    if ($existing) {
        $plain = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($file), $null, $scope)
        $profiles = [Text.Encoding]::UTF8.GetString($plain) | ConvertFrom-Json
        if ($profiles.Count -ne 6) { throw 'Unexpected profile format.' }
    } else {
        if (Test-Path (Join-Path $dir 'orca.json')) { throw 'Restore the matching profile file before using this cache.' }
        $profiles = @(1..6 | ForEach-Object { [pscustomobject]@{} })
    }
    if ($Provider -eq 'Codex') {
        $session = (Get-Content -LiteralPath (Join-Path $CodexHome 'auth.json') -Raw -Encoding UTF8 | ConvertFrom-Json).tokens
        $jwt = $session.id_token.Split('.')[1].Replace('-','+').Replace('_','/')
        $jwt = $jwt.PadRight([int]([Math]::Ceiling($jwt.Length / 4.0) * 4), '=')
        $email = ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($jwt)) | ConvertFrom-Json).email
        if (!$email -or !$session.access_token -or !$session.account_id) { throw 'Sign in to Codex on Windows first.' }
        $matchesByEmail = @(0..3 | Where-Object { $profiles[$_].email -eq $email })
        if ($matchesByEmail.Count) {
            $index = $matchesByEmail[0]
            if ($matchesByEmail.Count -ne 1 -or ($Slot -and $index -ne ($Slot-1)) -or $profiles[$index].account -ne $session.account_id) {
                throw 'Codex profile mismatch.'
            }
        } elseif ($Slot) {
            $index = $Slot - 1
        } else { throw 'Choose an empty Codex slot with -Slot 1 through 4.' }
        $profile = @{email=$email; account=$session.account_id; access=$session.access_token}
    } elseif ($Provider -eq 'Claude') {
        $index = 4
        $session = (Get-Content "$env:USERPROFILE\.claude\.credentials.json" -Raw -Encoding UTF8 | ConvertFrom-Json).claudeAiOauth
        $email = (Get-Content "$env:USERPROFILE\.claude.json" -Raw -Encoding UTF8 | ConvertFrom-Json).oauthAccount.emailAddress
        if (!$email -or !$session.accessToken -or $session.expiresAt -le [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) {
            throw 'Sign in to Claude Code on Windows first.'
        }
        $profile = @{email=$email; access=$session.accessToken}
    } else {
        $index = 5
        $email = (Get-Content "$env:USERPROFILE\.gemini\antigravity-cli\antigravity-oauth-token" -Raw -Encoding UTF8 | ConvertFrom-Json).id_token_email
        if (!$email) { throw 'Sign in to agy on Windows first.' }
        $profile = @{email=$email}
    }
    if ($profiles[$index].email -and $profiles[$index].email -ne $email) { throw 'Slot already linked to another account.' }
    if (!$profiles[$index].email -or $profiles[$index].skip_cache) { $profile.skip_cache = $true }
    if ($Provider -eq "Codex") { $profile.home = (Resolve-Path -LiteralPath $CodexHome).Path }
    $profiles[$index] = $profile
    $updated = [Text.Encoding]::UTF8.GetBytes(($profiles | ConvertTo-Json -Depth 8 -Compress))
    $blob = [Security.Cryptography.ProtectedData]::Protect($updated,$null,$scope)
    [IO.File]::WriteAllBytes("$file.new",$blob)
    if ($existing) { [IO.File]::Replace("$file.new",$file,"$file.bak") }
    else { [IO.File]::Move("$file.new",$file) }
    Write-Output 'Profile saved. Restart Orbit.'
} finally { $lock.Dispose() }
