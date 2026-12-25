param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference='Stop'
$dir=Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$local=$env:LOCALAPPDATA
$userRoot=$env:USERPROFILE
try {
    New-Item -ItemType Directory -Path "$dir\.local\bin" | Out-Null
    $env:LOCALAPPDATA=$dir
    $env:USERPROFILE=$dir
    $tools=& $Executable tools | ConvertFrom-Json
    if ($tools.Count -lt 23) {throw 'Invalid tool catalog'}
    foreach ($bin in 'auggie','dsh','lms','cursor-agent') {
        if ($tools.bin -notcontains $bin) {throw "Missing CLI $bin"}
    }
    Add-Type -OutputAssembly "$dir\.local\bin\copilot.exe" -OutputType ConsoleApplication -TypeDefinition @'
using System;
using System.IO;
public class FakeLogin {
 public static void Main(string[] args) {
  File.WriteAllText(Path.Combine(Environment.GetEnvironmentVariable("USERPROFILE"),"args.txt"),string.Join(" ",args));
 }
}
'@
    $result=& $Executable signin copilot | ConvertFrom-Json
    for($i=0;$i -lt 40 -and !(Test-Path "$dir\args.txt");$i++){Start-Sleep -Milliseconds 100}
    if (!$result.started -or (Get-Content "$dir\args.txt") -ne "login"){throw "CLI login mismatch"}

    $reported=& $Executable report Claude 42 4000000000 | ConvertFrom-Json
    if (!$reported.saved -or $reported.provider -ne 'Claude') {throw 'Report failed'}
    $live=& $Executable live | ConvertFrom-Json
    if ($live.Count -lt 1 -or $live[0].primary_left -ne 58) {throw 'Live telemetry read failed'}

    $hook=& $Executable install-hook | ConvertFrom-Json
    if (!$hook.installed -or !(Test-Path "$dir\.claude\settings.json")) {throw 'Hook install failed'}
    'CLI tools, live telemetry reporting and hook installation passed'
} finally {
    $env:LOCALAPPDATA=$local
    $env:USERPROFILE=$userRoot
    if (Test-Path -LiteralPath $dir) {Remove-Item -LiteralPath $dir -Recurse}
}
