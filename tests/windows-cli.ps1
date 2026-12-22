param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference='Stop'
$dir=Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$local=$env:LOCALAPPDATA
$userRoot=$env:USERPROFILE
try {
    New-Item -ItemType Directory -Path "$dir\agy\bin" | Out-Null
    Add-Type -OutputAssembly "$dir\agy\bin\agy.exe" -OutputType ConsoleApplication -TypeDefinition @'
using System;
public class Inventory {
  public static int Main(string[] args) {
    if (args.Length != 1 || args[0] != "models") return 2;
    string home = Environment.GetEnvironmentVariable("USERPROFILE");
    Console.WriteLine(home.EndsWith("-trial") ? "other\tOther" : "hydrogen\tHydrogen");
    return 0;
  }
}
'@
    $env:LOCALAPPDATA=$dir
    $env:USERPROFILE=$dir
    $tools=& $Executable tools | ConvertFrom-Json
    if ($tools.Count -lt 23 -or ($tools|Where-Object live_quota)) {throw 'Invalid tool capabilities'}
    foreach ($bin in 'auggie','dsh','lms','cursor-agent') {
        if ($tools.bin -notcontains $bin) {throw "Missing CLI $bin"}
    }
    New-Item -ItemType Directory "$dir\.local\bin" | Out-Null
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
    if (!$result.started -or $result.verified -or (Get-Content "$dir\args.txt") -ne "login"){throw "CLI login mismatch"}
    foreach ($id in @('trial','duplicate') + (1..20)) {
        $name=if($id -eq 'duplicate'){'1'}else{"$id"}
        $homeDir=Join-Path $dir "Orbit\profiles\agy\profile-$id\.gemini\antigravity-cli"
        New-Item -ItemType Directory -Path $homeDir | Out-Null
        @{id_token_email="$name@example.org"}|ConvertTo-Json|Set-Content -Encoding Ascii "$homeDir\antigravity-oauth-token"
    }
    $output=& $Executable plan hydrogen 22
    $plan=$output|ConvertFrom-Json
    if ($LASTEXITCODE -ne 0 -or $plan.profiles.Count -ne 20 -or $plan.shortfall -ne 2 -or $plan.executed -or $plan.profiles -contains 'trial' -or $output -match '@') { throw 'Invalid profile selection' }
    'Model filtering, identity deduplication and shortfall passed'
} finally {
    $env:LOCALAPPDATA=$local
    $env:USERPROFILE=$userRoot
    if (Test-Path -LiteralPath $dir) {Remove-Item -LiteralPath $dir -Recurse}
}
