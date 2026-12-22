# Sample native window bounds during the real demo transition, at 100% scaling.
# This measures geometry updates, not frames scanned out by the GPU.
param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Diagnostics;
using System.Collections.Generic;
public static class MonitorOrbit {
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] static extern int GetDeviceCaps(IntPtr dc, int index);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,int m,int w,int l);
    struct RECT {public int left,top,right,bottom;}
    public static int Rate(){
        IntPtr dc=GetDC(IntPtr.Zero);
        try{return GetDeviceCaps(dc,116);}finally{ReleaseDC(IntPtr.Zero,dc);}
    }
    public static string Sample(IntPtr h,bool dock){
        RECT r;
        GetWindowRect(h,out r);
        int last=r.right-r.left;
        if(last!=(dock?984:520))throw new Exception("Expected a 100% scale primary display, got width "+last+" handle "+h);
        if(dock){PostMessage(h,6,1,0);System.Threading.Thread.Sleep(80);}
        var clock=Stopwatch.StartNew();
        if(dock){PostMessage(h,6,0,0);}else{
            int point=330+(55<<16);
            PostMessage(h,512,0,point);PostMessage(h,513,1,point);PostMessage(h,514,0,point);
        }
        var frames=new List<double>();
        while(clock.ElapsedMilliseconds<1200){
            GetWindowRect(h,out r);
            int width=r.right-r.left;
            if(last!=width){
                if(dock?width>last:width<last)throw new Exception("Unexpected reversal");
                frames.Add(clock.Elapsed.TotalMilliseconds);
                last=width;
            }
            if(last==(dock?520:984))break;
            System.Threading.Thread.SpinWait(700);
        }
        if(last!=(dock?520:984))throw new Exception("Missing endpoint");
        if(frames.Count==1)return "Immediate (check Windows animations)";
        var gaps=new List<double>();
        for(int i=1;i<frames.Count;i++)gaps.Add(frames[i]-frames[i-1]);
        gaps.Sort();
        return String.Format("{0}: first change {1:0.0} ms, end {2:0.0} ms, {3} widths, median gap {4:0.00} ms, max {5:0.00} ms",dock?"Dock":"Return",frames[0],frames[frames.Count-1],frames.Count,gaps[gaps.Count/2],gaps[gaps.Count-1]);
    }
}
'@
$p=Start-Process -FilePath (Resolve-Path $Executable).Path -ArgumentList '--demo --no-tray' -PassThru
try {
    for($n=0;$n -lt 50;$n++){
        Start-Sleep -Milliseconds 100
        $p.Refresh()
        if($p.HasExited){throw "Orbit exited during startup"}
        if($p.MainWindowHandle -ne [IntPtr]::Zero){break}
    }
    Start-Sleep -Milliseconds 100
    "Display $([MonitorOrbit]::Rate()) Hz"
    foreach($i in 1..3){
        [MonitorOrbit]::Sample($p.MainWindowHandle,$true)
        Start-Sleep -Milliseconds 300
        [MonitorOrbit]::Sample($p.MainWindowHandle,$false)
        Start-Sleep -Milliseconds 300
    }
}finally{if(!$p.HasExited){[void]$p.CloseMainWindow()}}
