param(
    [string]$Installer = 'dist\Orbit-Setup-x64.exe',
    [Parameter(Mandatory)][string]$Executable
)
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:TEMP ("Orbit setup " + [guid]::NewGuid())
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Orbit.lnk'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OrbitAI'
if ((Test-Path $link) -or (Test-Path $key)) { throw 'Run on a profile without an existing Orbit installation.' }
$expected = (Get-FileHash $Executable).Hash
$binary = Join-Path $folder 'orbit.exe'
$sentinel = Join-Path $folder 'keep.txt'
try {
    foreach ($pass in 1,2) {
        $run = Start-Process (Resolve-Path $Installer).Path -ArgumentList "/S /D=$folder" -Wait -PassThru
        if ($run.ExitCode -ne 0 -or !(Test-Path $link)) { throw "Install pass $pass failed" }
        if ((Get-FileHash $binary).Hash -ne $expected) { throw 'Installed binary mismatch' }
        if ((& "$folder\orbit-cli.exe" --version | ConvertFrom-Json).version -ne (Get-Item $binary).VersionInfo.ProductVersion) {throw 'CLI version mismatch'}
        if (!(Test-Path "$folder\TERMS.md")) { throw 'Missing terms' }
        if ((Get-ItemProperty $key).DisplayVersion -ne (Get-Item $binary).VersionInfo.ProductVersion) { throw 'Version mismatch' }
        if ($pass -eq 1) { Set-Content $sentinel 'unrelated file' }
    }
} finally {
    if (Test-Path "$folder\Uninstall.exe") {
        $remove = Start-Process "$folder\Uninstall.exe" -ArgumentList "/S _?=$folder" -Wait -PassThru
        if ($remove.ExitCode -ne 0) { throw 'Uninstall failed' }
        Remove-Item -LiteralPath "$folder\Uninstall.exe" -ErrorAction SilentlyContinue
    }
}
if ((Test-Path $link) -or (Test-Path $key) -or (Test-Path $binary)) { throw 'Incomplete uninstall' }
if ((Get-Content $sentinel) -ne 'unrelated file') { throw 'Unrelated file changed' }
Remove-Item -LiteralPath $sentinel
[IO.Directory]::Delete($folder)
'Installer, update and uninstall passed'
