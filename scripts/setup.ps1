# Link one Windows CLI account. Only store the fields needed for usage checks.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Codex','Claude','Antigravity')][string]$Provider,
    [ValidateRange(1,2147483647)][int]$Slot,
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
        $records=@([Text.Encoding]::UTF8.GetString($plain) | ConvertFrom-Json)
        $profiles=@(for ($i=0; $i -lt $records.Count; $i++) {
            $record=$records[$i]
            if (!$record.provider) {
                if ($records.Count -ne 6) { throw 'Unknown legacy format.' }
                if (!$record.email) { continue }
                $kind=if ($i -eq 4) {'Claude'} elseif ($i -eq 5) {'Antigravity'} else {'Codex'}
                $record | Add-Member provider $kind
                $record | Add-Member cache_index $i
            }
            $record
        })
    } else {
        $profiles=@()
    }
    if ($Provider -eq 'Codex') {
        $session = (Get-Content -LiteralPath (Join-Path $CodexHome 'auth.json') -Raw -Encoding UTF8 | ConvertFrom-Json).tokens
        $jwt = $session.id_token.Split('.')[1].Replace('-','+').Replace('_','/')
        $jwt = $jwt.PadRight([int]([Math]::Ceiling($jwt.Length / 4.0) * 4), '=')
        $email = ([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($jwt)) | ConvertFrom-Json).email
        if (!$email -or !$session.access_token -or !$session.account_id) { throw 'Sign in to Codex on Windows first.' }
        $profile = @{email=$email; account=$session.account_id; access=$session.access_token}
    } elseif ($Provider -eq 'Claude') {
        $session = (Get-Content "$env:USERPROFILE\.claude\.credentials.json" -Raw -Encoding UTF8 | ConvertFrom-Json).claudeAiOauth
        $email = (Get-Content "$env:USERPROFILE\.claude.json" -Raw -Encoding UTF8 | ConvertFrom-Json).oauthAccount.emailAddress
        if (!$email -or !$session.accessToken -or $session.expiresAt -le [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) {
            throw 'Sign in to Claude Code on Windows first.'
        }
        $profile = @{email=$email; access=$session.accessToken}
    } else {
        $email = (Get-Content "$env:USERPROFILE\.gemini\antigravity-cli\antigravity-oauth-token" -Raw -Encoding UTF8 | ConvertFrom-Json).id_token_email
        if (!$email) { throw 'Sign in to agy on Windows first.' }
        $profile = @{email=$email}
    }
    $profile.provider=$Provider
    $profile.skip_cache=$true
    if ($Provider -eq "Codex") { $profile.home = (Resolve-Path -LiteralPath $CodexHome).Path }
    $index=$profiles.Count
    for ($i=0;$i -lt $profiles.Count;$i++) {
        if ($profiles[$i].provider -eq $Provider -and $profiles[$i].email -eq $email) {
            if ($profiles[$i].account -ne $profile.account) {throw 'Workspace mismatch.'}
            $index=$i
            break
        }
    }
    if ($Slot -and $Slot -ne ($index+1)) {throw 'Position mismatch. Omit Slot to append a new account.'}
    if ($index -eq $profiles.Count) { $profiles+=@($profile) } else {
        $profile.skip_cache=$profiles[$index].skip_cache
        $profile.cache_index=$profiles[$index].cache_index
        $profiles[$index]=$profile
    }
    $updated = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json -InputObject $profiles -Depth 8 -Compress))
    $blob = [Security.Cryptography.ProtectedData]::Protect($updated,$null,$scope)
    [IO.File]::WriteAllBytes("$file.new",$blob)
    if ($existing) { [IO.File]::Replace("$file.new",$file,"$file.bak") }
    else { [IO.File]::Move("$file.new",$file) }
    Write-Output 'Profile saved. Restart Orbit.'
} finally { $lock.Dispose() }
