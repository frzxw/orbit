# Interactive Windows desktop at 100% scale. This test uses a temporary
# activation message and samples layered hit regions without moving the mouse.
param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class AutoUI {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int message, int w, int l);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT cursor);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT point);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int cmd);
    public static bool Click(IntPtr h,int x,int y){
    int point=x+(y<<16);
    return PostMessage(h,512,0,point) && PostMessage(h,513,1,point) && PostMessage(h,514,0,point);
}
public struct RECT {public int left,top,right,bottom;}
    public struct POINT {public int x,y;}
}
'@
function Send-OrbitClick([int]$x,[int]$y) {
    if(![AutoUI]::Click($h,$x,$y)){throw 'Could not post click'}
    Start-Sleep -Milliseconds 160
}
function Assert-OrbitView([string]$Expected){
    $r=New-Object AutoUI+RECT
    if(![AutoUI]::GetWindowRect($h,[ref]$r)){throw 'Orbit window unavailable'}
    $pt=New-Object AutoUI+POINT
    $pt.x=$r.right-240
    $pt.y=$r.top+280
    $width=$r.right-$r.left
    $actual=if ($width -eq 984){'Manager'}elseif ($width -ne 520){"Width $width"}elseif ([AutoUI]::WindowFromPoint($pt) -eq $h){'Widget'}else{'Pill'}
    if($actual -ne $Expected){throw "Expected $Expected, found $actual"}
    if($actual -eq 'Pill'){
        $pt.x=$r.right-20
        if ([AutoUI]::WindowFromPoint($pt) -ne $h){throw 'Pill is not clickable'}
    }
    "Verified $actual"
}
function Wait-OrbitPill {
    # Actual hover deliberately postpones collapse. Allow the desktop user to
    # leave the widget without moving their pointer or masking a stuck timer.
    $pt=New-Object AutoUI+POINT
    $outside=[Diagnostics.Stopwatch]::StartNew()
    $total=[Diagnostics.Stopwatch]::StartNew()
    while ($outside.ElapsedMilliseconds -lt 2800) {
        if ($total.ElapsedMilliseconds -gt 15000) {throw 'Pointer did not leave the widget for a full idle interval'}
        if (![AutoUI]::GetCursorPos([ref]$pt)){throw 'Cannot sample cursor'}
        if ([AutoUI]::WindowFromPoint($pt) -eq $h){$outside.Restart()}
        Start-Sleep -Milliseconds 50
    }
    Assert-OrbitView Pill
}
function Set-TestFocus([int]$Active){
    if(![AutoUI]::PostMessage($h,6,$Active,0)){throw 'WM_ACTIVATE failed'}
    Start-Sleep -Milliseconds 120
}
$p=Start-Process -FilePath (Resolve-Path $Executable).Path -ArgumentList '--demo --no-tray' -WindowStyle Minimized -PassThru
try{
    # Start in the background so desktop focus changes during launch do not
    # race the synthetic activation sequence.
    Start-Sleep -Milliseconds 850
    $p.Refresh()
    $h=$p.MainWindowHandle
    if(!$h.ToInt64()){throw 'No Orbit window'}
    [void][AutoUI]::ShowWindowAsync($h,9)
    Set-TestFocus 1
    Assert-OrbitView Manager
    Send-OrbitClick 844 262
    Set-TestFocus 0
    Start-Sleep -Milliseconds 1550
    Assert-OrbitView Manager
    Set-TestFocus 1
    [void][AutoUI]::PostMessage($h,256,27,0)
    [void][AutoUI]::PostMessage($h,257,27,0)
    Start-Sleep -Milliseconds 200
    Set-TestFocus 0
    Set-TestFocus 1
    Start-Sleep -Milliseconds 1200
    Assert-OrbitView Manager
    Set-TestFocus 0
    Start-Sleep -Milliseconds 1600
    Assert-OrbitView Widget
    Wait-OrbitPill
    $start=New-Object AutoUI+RECT
    [void][AutoUI]::GetWindowRect($h,[ref]$start)
    if (![AutoUI]::PostMessage($h,513,1,(499+(280 -shl 16)))) { throw 'Pill press failed' }
    Start-Sleep -Milliseconds 550
    Assert-OrbitView Pill
    if (![AutoUI]::PostMessage($h,512,1,(499+(340 -shl 16)))) { throw 'Pill drag failed' }
    Start-Sleep -Milliseconds 250
    $moved=New-Object AutoUI+RECT
    [void][AutoUI]::GetWindowRect($h,[ref]$moved)
    if ($moved.top -ne $start.top+60) {throw 'Pill did not track the drag'}
    if (![AutoUI]::PostMessage($h,514,0,(499+(280 -shl 16)))) { throw 'Pill release failed' }
    Start-Sleep -Milliseconds 650
    Assert-OrbitView Pill
    Send-OrbitClick 499 280
    Start-Sleep -Milliseconds 500
    Assert-OrbitView Widget
    Send-OrbitClick 327 55
    Start-Sleep -Milliseconds 550
    Assert-OrbitView Manager
    Set-TestFocus 1
    [void][AutoUI]::ShowWindowAsync($h,6)
    Start-Sleep -Milliseconds 1400
    [void][AutoUI]::ShowWindowAsync($h,9)
    Start-Sleep -Milliseconds 600
    Set-TestFocus 1
    Start-Sleep -Milliseconds 380
    Assert-OrbitView Manager
    Send-OrbitClick 842 39
    Start-Sleep -Milliseconds 450
    Assert-OrbitView Widget
    Wait-OrbitPill
    'Automatic navigation passed'
}finally{
    if(!$p.HasExited){[void]$p.CloseMainWindow()}
}
