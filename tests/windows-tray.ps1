param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class OrbitTray {
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,int msg,int w,int l);
 public struct Rect { public int x,y,right,bottom; }
}
'@
function Send-EventToOrbit($message,$w,$l) {
    if (![OrbitTray]::PostMessage($h,$message,$w,$l)) { throw "Could not send $message" }
}
function Get-OrbitBounds {
    $r=New-Object OrbitTray+Rect
    if (![OrbitTray]::GetWindowRect($h,[ref]$r)) {throw 'Missing window'}
    return $r
}
$p=Start-Process (Resolve-Path $Executable).Path -ArgumentList '--demo --no-auto' -PassThru
$panel=New-Object Windows.Forms.Form
try {
    Start-Sleep -Milliseconds 1100
    $p.Refresh()
    $h=$p.MainWindowHandle
    Send-EventToOrbit 16 0 0
    Start-Sleep -Milliseconds 350
    if ($p.HasExited -or [OrbitTray]::IsWindowVisible($h)) { throw 'Close should hide to tray' }
    Send-EventToOrbit 32770 1 514
    Start-Sleep -Milliseconds 500
    if (![OrbitTray]::IsWindowVisible($h)) { throw 'Tray did not restore' }
    Send-EventToOrbit 32771 2 0
    Start-Sleep -Milliseconds 500
    $before=Get-OrbitBounds
    Send-EventToOrbit 513 1 (36+(55 -shl 16))
    Send-EventToOrbit 514 0 (36+(145 -shl 16))
    Start-Sleep -Milliseconds 450
    $after=Get-OrbitBounds
    if ($after.y -le $before.y) {throw 'Drag failed'}
    $screen=[Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $panel.FormBorderStyle='None'
    $panel.StartPosition='Manual'
    $panel.Bounds=New-Object Drawing.Rectangle ($screen.Right-80),0,80,$screen.Height
    $panel.TopMost=$true
    $panel.Show()
    [Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 2200
    $shifted=Get-OrbitBounds
    if ($shifted.right -gt $panel.Left){throw 'Panel overlaps widget'}
    $panel.Close()
    Start-Sleep -Milliseconds 2200
    if ((Get-OrbitBounds).right -ne $after.right){throw 'Widget failed to return'}
    'Tray restore, drag and collision handling passed'
} finally {
    $panel.Dispose()
    if (!$p.HasExited) { [void][OrbitTray]::PostMessage($h,18,0,0);if(!$p.WaitForExit(2000)){$p.Kill()} }
}
