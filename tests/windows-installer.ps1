param(
    [string]$Installer = 'dist\Orbit-Setup-x64.exe',
    [Parameter(Mandatory)][string]$Executable
)
$ErrorActionPreference = 'Stop'
$destination = Join-Path $env:TEMP ("Orbit setup " + [guid]::NewGuid())
# Windows Shell expands 8.3 paths such as RUNNER~1 in shortcut targets.
Add-Type -TypeDefinition @"
using System.Runtime.InteropServices;
using System.Text;
public static class OrbitSetupPaths {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern uint GetLongPathName(string path, StringBuilder result, int length);
}
"@
$expanded = New-Object System.Text.StringBuilder 32768
$length = [OrbitSetupPaths]::GetLongPathName($env:TEMP, $expanded, $expanded.Capacity)
if (!$length -or $length -ge $expanded.Capacity) { throw 'Cannot resolve temporary directory' }
$folder = Join-Path $expanded.ToString() (Split-Path $destination -Leaf)
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Orbit.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Orbit.lnk'
$shell = New-Object -ComObject WScript.Shell
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OrbitAI'
if ((Test-Path $desktop) -or (Test-Path $link) -or (Test-Path $key)) { throw 'Run on a profile without an existing Orbit installation.' }
$expected = (Get-FileHash $Executable).Hash
$binary = Join-Path $folder 'orbit.exe'
$sentinel = Join-Path $folder 'keep.txt'
try {
    New-Item -ItemType Directory -Path $folder | Out-Null
    Set-Content $sentinel 'unrelated file'
    $license = Join-Path $folder 'LICENSE'
    Set-Content $license 'existing license'
    $blocked = Start-Process (Resolve-Path $Installer).Path -ArgumentList "/S /D=$destination" -Wait -PassThru
    if ($blocked.ExitCode -eq 0 -or (Test-Path $key) -or (Test-Path $binary) -or (Get-Content $license) -ne 'existing license') {
        throw 'Installer did not protect an unrelated license'
    }
    Remove-Item -LiteralPath $license
    $foreign = $shell.CreateShortcut($desktop)
    $foreign.TargetPath = $sentinel
    $foreign.Save()
    foreach ($pass in 0..5) {
        $options = switch ($pass) { 3 {'/NODESKTOP'} 5 {'/DESKTOP'} default {''} }
        $arguments = if ($pass -eq 4) { '/S' } else { "/S $options /D=$destination" }
        $run = Start-Process (Resolve-Path $Installer).Path -ArgumentList $arguments -Wait -PassThru
        if ($run.ExitCode -ne 0 -or !(Test-Path $link)) { throw "Install pass $pass failed" }
        if ($shell.CreateShortcut($link).TargetPath -ne $binary) {throw "Expected $binary, found $($shell.CreateShortcut($link).TargetPath) on pass $pass"}
        if ($pass -eq 0) {
            if ($shell.CreateShortcut($desktop).TargetPath -ne $sentinel) { throw 'Overwrote unrelated shortcut' }
            Remove-Item -LiteralPath $desktop
        } elseif ($pass -in 3,4) {
            if(Test-Path $desktop){throw "Desktop opt-out failed on pass $pass"}
        } elseif (!(Test-Path $desktop) -or $shell.CreateShortcut($desktop).TargetPath -ne $binary) {
            throw "Incorrect Desktop shortcut on pass $pass"
        }
        $entry=Get-ItemProperty $key
        if ($entry.InstallLocation -ne $folder -or $entry.DisplayName -ne "Orbit" -or $entry.EstimatedSize -lt 1 -or $entry.InstallDate -notmatch '^\d{8}$' -or $entry.UninstallString -ne ('"'+$folder+'\Uninstall.exe"') -or $entry.QuietUninstallString -ne ($entry.UninstallString+' /S')) {throw "Installed apps metadata mismatch"}
        if ((Get-FileHash $binary).Hash -ne $expected) { throw 'Installed binary mismatch' }
        if ((& "$folder\orbit-cli.exe" --version | ConvertFrom-Json).version -ne (Get-Item $binary).VersionInfo.ProductVersion) {throw 'CLI version mismatch'}
        if (!(Test-Path "$folder\TERMS.md")) { throw 'Missing terms' }
        if ((Get-ItemProperty $key).DisplayVersion -ne (Get-Item $binary).VersionInfo.ProductVersion) { throw 'Version mismatch' }
    }
    $locked = [IO.File]::Open("$folder\orbit-cli.exe", 'Open', 'Read', 'None')
    try {
        $blocked = Start-Process (Resolve-Path $Installer).Path -ArgumentList '/S' -Wait -PassThru
        if (!$blocked.ExitCode -or (Get-FileHash $binary).Hash -ne $expected) { throw 'Locked update was not blocked' }
    } finally { $locked.Dispose() }
} finally {
    if ((Test-Path $desktop) -and $shell.CreateShortcut($desktop).TargetPath -eq $sentinel) {
        Remove-Item -LiteralPath $desktop
    }
    if (Test-Path "$folder\Uninstall.exe") {
        $remove = Start-Process "$folder\Uninstall.exe" -ArgumentList "/S _?=$folder" -Wait -PassThru
        if ($remove.ExitCode -ne 0) { throw 'Uninstall failed' }
        Remove-Item -LiteralPath "$folder\Uninstall.exe" -ErrorAction SilentlyContinue
    }
}
if ((Test-Path $desktop) -or (Test-Path $link) -or (Test-Path $key) -or (Test-Path $binary)) { throw 'Incomplete uninstall' }
if ((Get-Content $sentinel) -ne 'unrelated file') { throw 'Unrelated file changed' }
Remove-Item -LiteralPath $sentinel
[IO.Directory]::Delete($folder)
'Installer, update and uninstall passed'
