param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class UITest {
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int width,int height,int flags);
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
public struct POINT { public int x,y; }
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
    Start-Sleep -Milliseconds 260
}
function Send-OrbitText([string]$v) {
 foreach($c in $v.ToCharArray()){[void][UITest]::PostMessage($h,258,[int]$c,0)}
 Start-Sleep -Milliseconds 260
}
$folder=Join-Path $env:TEMP ([guid]::NewGuid().ToString())
$psi=New-Object Diagnostics.ProcessStartInfo
$psi.UseShellExecute=$false
$psi.FileName=(Resolve-Path -LiteralPath $Executable).Path
$psi.EnvironmentVariables["LOCALAPPDATA"]=$folder
$psi.EnvironmentVariables["USERPROFILE"]=$folder
$psi.EnvironmentVariables["APPDATA"]=$folder
$psi.Arguments='--no-auto --no-tray'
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
 Send-OrbitClick 890 39
 Start-Sleep -Milliseconds 500
 [void][UITest]::GetWindowRect($h,[ref]$r)
 $maxWidth=$r.right-$r.left
 if ($maxWidth -gt 984) {
    Send-OrbitClick ($maxWidth-[math]::Round(94*[math]::Min(1.125,[math]::Min($maxWidth/984,($r.bottom-$r.top)/704)))) ([math]::Round(39*[math]::Min(1.125,[math]::Min($maxWidth/984,($r.bottom-$r.top)/704))))
    Start-Sleep -Milliseconds 400
    [void][UITest]::GetWindowRect($h,[ref]$r)
    if ($r.right-$r.left -ne 984){throw "Restore failed"}
 }else{throw "Maximize failed or insufficient workspace"}
 Send-OrbitClick 492 472
 if (!(Test-Path "$folder\Orbit\welcome-seen")){throw "First launch not recorded"}

 Send-OrbitClick 354 189
 Send-OrbitClick 237 214
 Send-OrbitClick 474 185
 Send-OrbitText 'alex@example.com'
 Send-OrbitClick 459 270
 Send-OrbitClick 245 274
 Send-OrbitClick 792 352
 Send-OrbitClick 480 558
 # Exercise the currency picker and convert back before saving.
 Send-OrbitClick 460 431
 Send-OrbitClick 350 214
 Send-OrbitClick 460 431
 Send-OrbitClick 239 214
 Send-OrbitClick 740 103
 Send-OrbitClick 300 270
 Send-OrbitText 'sample-model'
 Send-OrbitClick 740 270
 Send-OrbitClick 190 105
 Send-OrbitClick 746 427
 Send-OrbitClick 780 620
 $path=Join-Path $folder 'Orbit\subscriptions.json'
 if(!(Test-Path $path)){throw "save failed"}
 $record=(Get-Content -Raw $path|ConvertFrom-Json).subscriptions[0]
 $record|ConvertTo-Json
 if($record.models[0] -ne "sample-model"){throw "Missing saved model"}
 if(!$record.anchor -or $record.anchor -ne $record.started){throw 'calendar selection failed'}
 if($record.provider -ne 'Codex' -or $record.plan -ne 'Business Standard' -or $record.cents -ne 24000 -or $record.cycle -ne 'Yearly'){throw 'data mismatch'}
 $invoiceHash=(Get-FileHash $path).Hash
 Send-OrbitClick 88 183
 Send-OrbitClick 350 214
 if((Get-FileHash $path).Hash -ne $invoiceHash){throw 'Display currency changed a saved invoice'}
 Send-OrbitClick 48 39
 Send-OrbitClick 599 39
 Send-OrbitClick 864 378
 Send-OrbitClick 865 210
 Send-OrbitClick 740 294
 Send-OrbitClick 125 353
 Send-OrbitClick 730 210
 Send-OrbitClick 694 282
 Send-OrbitClick 790 354
 Send-OrbitClick 814 426
 Send-OrbitClick 853 498
 Send-OrbitClick 860 210
 Send-OrbitClick 125 241
 Send-OrbitClick 857 378
 Send-OrbitClick 705 462
 Send-OrbitClick 830 546
 Send-OrbitClick 750 117
 Send-OrbitClick 315 204
 $sidebar=Get-Content -Raw "$folder\Orbit\sidebar.json" | ConvertFrom-Json
 $prefs=$sidebar.preferences
 if (!$prefs.silent -or $prefs.quota_events -ne 1 -or $prefs.low -ne 2 -or $prefs.renewal_notice -ne 3 -or !$prefs.connection_notifications){throw "Notification options failed"}
 if ($sidebar.preferences.language -ne "Indonesian" -or $sidebar.preferences.alerts -ne 2 -or $sidebar.preferences.scale -ne 2){throw "Language, alerts or zoom did not persist"}
 if (!$sidebar.preferences.reduce_motion -or !$sidebar.preferences.private_widget -or $sidebar.preferences.rows -ne 3){throw "Settings persistence failed"}
 if ($sidebar.hidden.Count -ne 0 -or $sidebar.sort -ne 1 -or $sidebar.reserve -ne 2){throw 'Sidebar preferences failed'}
 Send-OrbitClick 261 39
 Send-OrbitClick 770 39
 $widths=@(foreach ($step in 1..18){[void][UITest]::GetWindowRect($h,[ref]$r);($r.right-$r.left); Start-Sleep -Milliseconds 24})
 Write-Output "Widths $widths"
 [void][UITest]::GetWindowRect($h,[ref]$r)
 if ($r.right-$r.left -ne 520){throw 'widget'}
 if ($r.bottom-$r.top -ne 250){throw "Empty widget must use a single row"}
 Send-OrbitClick 198 55
 $preference=Join-Path $folder 'Orbit\quota-view.json'
 if ((Get-Content -Raw $preference|ConvertFrom-Json) -ne 'used'){throw 'Used preference'}
 Send-OrbitClick 107 55
 if ((Get-Content -Raw $preference|ConvertFrom-Json) -ne 'remaining'){throw 'Remaining preference'}
 Send-OrbitClick 340 56
 Start-Sleep -Milliseconds 750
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
 Send-OrbitClick 490 40
 Send-OrbitClick 649 123
 Send-OrbitClick 590 222
 Start-Sleep -Milliseconds 1300
 Send-OrbitClick 260 205
 Send-OrbitClick 730 545
 Start-Sleep -Milliseconds 350
 $file=Join-Path $folder 'QuotaIsland\profiles.dpapi'
 if(Test-Path $file){throw 'Missing CLI should not create a link'}
 Send-OrbitClick 595 545
 # A background Claude helper should get the code from Orbit without a console.
 New-Item -ItemType Directory "$folder\.local\bin" | Out-Null
 Add-Type -OutputAssembly "$folder\.local\bin\claude.exe" -OutputType ConsoleApplication -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
public class FakeClaude {
    [DllImport("kernel32.dll")] static extern IntPtr GetConsoleWindow();
    public static int Main(string[] args) {
        if(String.Join(" ",args)!="auth login" || GetConsoleWindow()!=IntPtr.Zero) return 1;
        Console.WriteLine("https://claude.ai/oauth/authorize?state=test");
        if(Console.ReadLine()!="orbit-test-code") return 2;
        string root=Environment.GetEnvironmentVariable("CLAUDE_CONFIG_DIR");
        File.WriteAllText(Path.Combine(root,".claude.json"),@"{""oauthAccount"":{""emailAddress"":""test@example.com""}}");
        File.WriteAllText(Path.Combine(root,".credentials.json"),@"{""claudeAiOauth"":{""expiresAt"":9999999999999,""accessToken"":""fixture""}}");
        return 0;
    }
}
'@
 Send-OrbitClick 649 123
 Send-OrbitClick 748 285
 Start-Sleep -Milliseconds 1700
 Send-OrbitClick 250 390
 Send-OrbitClick 250 390
 Send-OrbitText 'orbit-test-code'
 Send-OrbitClick 730 390
 Start-Sleep -Milliseconds 1100
 if(!(Test-Path "$folder\Orbit\profiles\claude\profile-*\.claude.json")){throw 'Hidden browser helper did not receive the pairing code'}
 if(Test-Path $file){throw 'Account saved before review'}
 Send-OrbitClick 595 545
 Send-OrbitClick 595 545
 New-Item -ItemType Directory "$folder\agy\bin","$folder\.gemini\antigravity-cli" | Out-Null
 '{"id_token_email":"test@example.com"}'|Set-Content -Encoding ASCII "$folder\.gemini\antigravity-cli\antigravity-oauth-token"
 Add-Type -OutputAssembly "$folder\agy\bin\agy.exe" -OutputType ConsoleApplication -TypeDefinition @'
using System;
using System.IO;
public class FakeUsage {
    public static void Main(string[] args){
        if (args.Length == 2 && args[0]=="login" && args[1]=="--no-browser"){
            string root=Environment.GetEnvironmentVariable("USERPROFILE");
            string dir=Path.Combine(root,".gemini","antigravity-cli");
            Directory.CreateDirectory(dir);
            File.WriteAllText(Path.Combine(dir,"antigravity-oauth-token"),@"{""id_token_email"":""paired@example.com""}");
            return;
        }
        if (args.Length == 2 && args[0] == "usage" && args[1] == "--json")
            System.Console.WriteLine(@"{""command"":{""data"":{""groups"":[{""buckets"":[{""id"":""gemini-5h"",""remaining_fraction"":0.8}]}]}}}");
    }
}
'@
 Send-OrbitClick 649 123
 Send-OrbitClick 590 352
 Send-OrbitClick 260 205
 Send-OrbitClick 730 545
 Start-Sleep -Milliseconds 500
 if(Test-Path $file){throw "No link before review"}
 '{"id_token_email":"changed@example.com"}'|Set-Content -Encoding ASCII "$folder\.gemini\antigravity-cli\antigravity-oauth-token"
 Send-OrbitClick 730 545
 Start-Sleep -Milliseconds 600
 if(Test-Path $file){throw "Session changed after review"}
 Send-OrbitClick 595 545
 Send-OrbitClick 424 473
 Start-Sleep -Milliseconds 1500
 if(Test-Path $file){throw "No link before pairing review"}
 if(!(Test-Path "$folder\Orbit\profiles\agy\profile-*\.gemini\antigravity-cli\antigravity-oauth-token")){throw "Missing paired profile"}
 Send-OrbitClick 730 545
 Start-Sleep -Milliseconds 1500
 Add-Type -AssemblyName System.Security
 function Get-TestEmail {
    $blob=[IO.File]::ReadAllBytes($file)
    $text=[Text.Encoding]::UTF8.GetString([Security.Cryptography.ProtectedData]::Unprotect($blob,$null,'CurrentUser'))
    return @($text|ConvertFrom-Json)[0].email
 }
 if ((Get-TestEmail) -ne 'paired@example.com'){throw 'link failed'}
 Send-OrbitClick 599 39
 Send-OrbitClick 125 241
 Send-OrbitClick 830 546
 Send-OrbitClick 860 313
 $sidebar=Get-Content -Raw "$folder\Orbit\sidebar.json" | ConvertFrom-Json
 if (!$sidebar.hidden[0]) {throw 'Hide first account failed'}
 Send-OrbitClick 490 39
 Send-OrbitClick 865 223
 Send-OrbitClick 208 545
 Send-OrbitClick 208 545
 Start-Sleep -Milliseconds 750
 if (Get-TestEmail){throw 'unlink failed'}
 # Exercise native per-pixel hit testing and verify the fixed corner.
 foreach($sx in -1,1){foreach($sy in -1,1){
    [void][UITest]::GetWindowRect($h,[ref]$r)
    $left=$r.left; $top=$r.top
    $cx=if($sx -lt 0){3}else{980}
    $cy=if($sy -lt 0){3}else{700}
    [void][UITest]::SetWindowPos($h,[IntPtr](-1),0,0,0,0,19)
    Start-Sleep -Milliseconds 100
    $pt=New-Object UITest+POINT
    $pt.x=$left+$cx; $pt.y=$top+$cy
    if([UITest]::WindowFromPoint($pt) -ne $h){throw "Corner is click-through $sx $sy"}
    [void][UITest]::PostMessage($h,513,1,($cx+($cy -shl 16)))
    [void][UITest]::PostMessage($h,514,0,((($cx-$sx*48) -band 65535)+(($cy-$sy*32) -shl 16)))
    Start-Sleep -Milliseconds 450
    [void][UITest]::GetWindowRect($h,[ref]$r)
    if($r.right-$r.left -ne 936 -or $r.bottom-$r.top -ne 672 -or $r.left -ne ($left+24*(1-$sx)) -or $r.top -ne ($top+16*(1-$sy))){throw "Diagonal resize failed $sx $sy"}
    $cx=if($sx -lt 0){14}else{921}
    $cy=if($sy -lt 0){14}else{657}
    [void][UITest]::PostMessage($h,513,1,($cx+($cy -shl 16)))
    [void][UITest]::PostMessage($h,514,0,((($cx+$sx*48) -band 65535)+(($cy+$sy*32) -shl 16)))
    Start-Sleep -Milliseconds 450
    [void][UITest]::GetWindowRect($h,[ref]$r)
    if($r.left -ne $left -or $r.top -ne $top -or $r.right-$r.left -ne 984 -or $r.bottom-$r.top -ne 704){throw "Diagonal restore failed $sx $sy"}
 }}
 "All four corners passed"
 # Drag the middle of the right edge toward the center.
 [void][UITest]::PostMessage($h,513,1,(981+(352 -shl 16)))
 [void][UITest]::PostMessage($h,514,0,(881+(352 -shl 16)))
 Start-Sleep -Milliseconds 500
 [void][UITest]::GetWindowRect($h,[ref]$r)
 if ($r.right-$r.left -ne 884){throw "Resize failed"}
 # At 884 x 704 the layout is scaled uniformly and centered vertically.
 Send-OrbitClick 263 35
 Send-OrbitClick 762 268
 Send-OrbitClick 318 206
 [void][UITest]::PostMessage($h,256,27,0)
 [void][UITest]::PostMessage($h,257,27,0)
 Start-Sleep -Milliseconds 300
 Send-OrbitClick 578 594
 Send-OrbitClick 671 35
 Start-Sleep -Milliseconds 500
 [void][UITest]::GetWindowRect($h,[ref]$r)
 if ($r.right-$r.left -ne 520){throw "Scaled navigation failed"}
 'Orbit smoke passed'
}finally{
 if(!$p.HasExited){[void]$p.CloseMainWindow()}
 if(Test-Path -LiteralPath $folder){Remove-Item -LiteralPath $folder -Recurse}
}
