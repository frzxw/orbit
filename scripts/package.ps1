[CmdletBinding()]
param([string]$Executable)
$ErrorActionPreference = 'Stop'
if ($Executable) { $Executable = (Resolve-Path -LiteralPath $Executable).Path }
Push-Location (Split-Path $PSScriptRoot)
$stage = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
try {
    if (!$Executable) {
        cargo build --locked --release --target x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
        $Executable = 'target\x86_64-pc-windows-msvc\release\orbit.exe'
    }
    $out = Join-Path $stage 'Orbit'
    New-Item -ItemType Directory -Force -Path "$out\docs",'dist' | Out-Null
    New-Item -ItemType Directory -Force -Path "$out/assets/brand" | Out-Null
    Copy-Item 'assets/brand/orbit-lockup.svg','assets/brand/orbit-light-lockup.svg','assets/brand/orbit.ico' -Destination "$out/assets/brand"
    Copy-Item -LiteralPath $Executable -Destination "$out\orbit.exe"
    Copy-Item -LiteralPath (Join-Path (Split-Path $Executable) 'orbit-cli.exe') -Destination $out
    Copy-Item 'scripts/Demo.cmd','scripts/Widget.cmd','README.md','TERMS.md','LICENSE','THIRD_PARTY_NOTICES.md','SECURITY.md','CONTRIBUTING.md','CODE_OF_CONDUCT.md','CHANGELOG.md' -Destination $out
    Copy-Item 'assets/fonts/LICENSE.txt' -Destination "$out/Inter-LICENSE.txt"
    Copy-Item 'assets/icons/LICENSE.txt' -Destination "$out/Icons-LICENSE.txt"
    Copy-Item 'docs/interface.md','docs/remote.png','docs/widgetsettings.png','docs/notifications.png','docs/usage.png','docs/currencies.png','docs/models.png','docs/clisettings.png','docs/profile.png','docs/link.png','docs/payments.md','docs/orbit.png','docs/welcome.png','docs/plans.png','docs/editor.png','docs/accounts.png','docs/open.png','docs/compact.png','docs/discovery.png','docs/sidebar.png','docs/directory.png','docs/settings.png','docs/wide.png','docs/pair.png','docs/requirements.md','docs/releases.md','docs/architecture.md','docs/cli.md','docs/plans.md','docs/workflows.md' -Destination "$out/docs"
    $zip = 'dist/Orbit-Windows-x64.zip'
    Compress-Archive -Path $out -DestinationPath $zip -Force
    $hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content "$zip.sha256" "$hash  Orbit-Windows-x64.zip" -Encoding Ascii
} finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse }
    Pop-Location
}
