param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class UITest {
[DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h,int message,int w,int l);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int message, int w, int l);
public static bool Click(IntPtr h,int x,int y){
    int point=x+(y<<16);
    return PostMessage(h,512,0,point) && PostMessage(h,513,1,point) && PostMessage(h,514,0,point);
}
public struct RECT {public int left,top,right,bottom;}
}
'@
function Send-OrbitClick([int]$x,[int]$y) {
    if(![UITest]::Click($h,$x,$y)){throw 'Could not post click'}
    Start-Sleep -Milliseconds 140
}
function Send-OrbitText([string]$v) {
 foreach($c in $v.ToCharArray()){[void][UITest]::PostMessage($h,258,[int]$c,0)}
 Start-Sleep -Milliseconds 180
}
$folder=Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$psi=New-Object Diagnostics.ProcessStartInfo
$psi.UseShellExecute=$false
$psi.FileName=(Resolve-Path -LiteralPath $Executable).Path
$psi.EnvironmentVariables["LOCALAPPDATA"]=$folder
$psi.EnvironmentVariables["USERPROFILE"]=$folder
$psi.EnvironmentVariables["APPDATA"]=$folder
$psi.Arguments='--no-auto'
$p=[Diagnostics.Process]::Start($psi)
try{
 Start-Sleep -Milliseconds 1200
 $p.Refresh()
 $h=$p.MainWindowHandle
 if(!$h.ToInt64()){throw 'no Orbit window'}
 $r=New-Object UITest+RECT
 [void][UITest]::GetWindowRect($h,[ref]$r)
 if ($r.right-$r.left -ne 984){throw "Smoke test requires 100% display scaling and a 984 x 760 or larger desktop"}
 foreach ($kind in 0,1) {
    if ([UITest]::SendMessage($h,127,$kind,0) -eq [IntPtr]::Zero){throw 'Missing window icon'}
 }
 Send-OrbitClick 844 262
 Send-OrbitClick 207 185
 Send-OrbitText 'Sample'
 Send-OrbitClick 474 185
 Send-OrbitText 'alex@example.com'
 Send-OrbitClick 220 267
 Send-OrbitText 'Family Plus'
 Send-OrbitClick 792 352
 Send-OrbitClick 480 558
 Send-OrbitClick 210 427
 Send-OrbitText '12.99'
 Send-OrbitClick 746 427
 Send-OrbitClick 780 620
 $path=Join-Path $folder 'Orbit\subscriptions.json'
 if(!(Test-Path $path)){throw "save failed"}
 $record=(Get-Content -Raw $path|ConvertFrom-Json).subscriptions[0]
 $record|ConvertTo-Json
 if(!$record.anchor -or $record.anchor -ne $record.started){throw 'calendar selection failed'}
 if($record.plan -ne 'Family Plus' -or $record.cents -ne 1299 -or $record.cycle -ne 'Yearly'){throw 'data mismatch'}
 Send-OrbitClick 770 39
 $widths=@(foreach ($step in 1..18){[void][UITest]::GetWindowRect($h,[ref]$r);($r.right-$r.left); Start-Sleep -Milliseconds 24})
 Write-Output "Widths $widths"
 [void][UITest]::GetWindowRect($h,[ref]$r)
 if ($r.right-$r.left -ne 520){throw 'widget'}
 Send-OrbitClick 198 55
 $preference=Join-Path $folder 'Orbit\quota-view.json'
 if ((Get-Content -Raw $preference|ConvertFrom-Json) -ne 'used'){throw 'Used preference'}
 Send-OrbitClick 107 55
 if ((Get-Content -Raw $preference|ConvertFrom-Json) -ne 'remaining'){throw 'Remaining preference'}
 Send-OrbitClick 340 56
 Start-Sleep -Milliseconds 450
 [void][UITest]::GetWindowRect($h,[ref]$r)
 if ($r.right-$r.left -ne 984){throw 'manager'}
 Send-OrbitClick 150 355
 Send-OrbitClick 651 270
 Send-OrbitClick 773 621
 if ((Get-Content -Raw $path|ConvertFrom-Json).subscriptions[0].status -ne "Paused"){throw 'edit failed'}
 Send-OrbitClick 150 355
 Send-OrbitClick 208 620
 Send-OrbitClick 208 620
 if ((Get-Content -Raw $path|ConvertFrom-Json).subscriptions.Count -ne 0){throw 'delete failed'}
 Send-OrbitClick 582 40
 Send-OrbitClick 866 223
 Send-OrbitClick 730 545
 Start-Sleep -Milliseconds 350
 $file=Join-Path $folder 'QuotaIsland\profiles.dpapi'
 if(Test-Path $file){throw 'Missing CLI should not create a link'}
 Send-OrbitClick 595 545
 New-Item -ItemType Directory "$folder\agy\bin","$folder\.gemini\antigravity-cli" | Out-Null
 '{"id_token_email":"test@example.com"}'|Set-Content -Encoding ASCII "$folder\.gemini\antigravity-cli\antigravity-oauth-token"
 Add-Type -OutputAssembly "$folder\agy\bin\agy.exe" -OutputType ConsoleApplication -TypeDefinition @'
public class FakeUsage {
    public static void Main(string[] args){
        if (args.Length == 2 && args[0] == "usage" && args[1] == "--json")
            System.Console.WriteLine(@"{""command"":{""data"":{""groups"":[{""buckets"":[{""id"":""gemini-5h"",""remaining_fraction"":0.8}]}]}}}");
    }
}
'@
 Send-OrbitClick 865 583
 Send-OrbitClick 730 545
 Start-Sleep -Milliseconds 900
 Add-Type -AssemblyName System.Security
 function Get-TestEmail {
    $blob=[IO.File]::ReadAllBytes($file)
    $text=[Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect($blob,$null,'CurrentUser'))
    return ($text|ConvertFrom-Json)[5].email
 }
 if ((Get-TestEmail) -ne 'test@example.com'){throw 'link failed'}
 Send-OrbitClick 865 583
 Send-OrbitClick 208 545
 Send-OrbitClick 208 545
 Start-Sleep -Milliseconds 450
 if (Get-TestEmail){throw 'unlink failed'}
 'Orbit smoke passed'
}finally{
 if(!$p.HasExited){[void]$p.CloseMainWindow()}
 if(Test-Path -LiteralPath $folder){Remove-Item -LiteralPath $folder -Recurse}
}
