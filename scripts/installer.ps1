[CmdletBinding()]
param([string]$Executable = 'target\x86_64-pc-windows-msvc\release\orbit.exe')
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    $exe = Get-Item -LiteralPath $Executable
    $version = $exe.VersionInfo.ProductVersion
    $manifest = Get-Content Cargo.toml -Raw
    if ($version -notmatch '^\d+\.\d+\.\d+$' -or !$manifest.Contains("version = `"$version`"")) {
        throw 'Rebuild Orbit to match the release version in Cargo.toml.'
    }
    $compiler = Get-Command makensis.exe -ErrorAction SilentlyContinue
    $nsis = if ($compiler) { $compiler.Source } else { "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
    if (!(Test-Path -LiteralPath $nsis)) { throw 'Install NSIS 3 before packaging.' }
    New-Item -ItemType Directory -Force dist | Out-Null
    & $nsis /V2 /WX "/DVERSION=$version" "/DEXE=$($exe.FullName)" "/DCLI=$($exe.DirectoryName)\orbit-cli.exe" installer\orbit.nsi
    if ($LASTEXITCODE -ne 0) { throw 'NSIS failed' }
    $hash = (Get-FileHash dist\Orbit-Setup-x64.exe).Hash.ToLowerInvariant()
    Set-Content dist\Orbit-Setup-x64.exe.sha256 "$hash  Orbit-Setup-x64.exe" -Encoding Ascii
} finally {
    Pop-Location
}
