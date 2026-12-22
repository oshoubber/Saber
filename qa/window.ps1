$ErrorActionPreference='Stop'
$results=Join-Path $PSScriptRoot '..\target\qa-saber'
New-Item -ItemType Directory -Force -Path $results | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class SaberQA {
 public delegate bool Visit(IntPtr h,IntPtr n);
 [DllImport("user32.dll")] public static extern bool EnumWindows(Visit cb, IntPtr n);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder b,int n);
 public static IntPtr Find(int pid){
    IntPtr result=IntPtr.Zero;
    EnumWindows((h,n)=>{int id=0;GetWindowThreadProcessId(h,out id); if(id==pid){var b=new System.Text.StringBuilder(4096);GetWindowTextW(h,b,4096);if(b.ToString().StartsWith("Saber")){result=h;return false;}}return true;},IntPtr.Zero);return result;
 }
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr v);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,[Out]int[] r);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,[Out]int[] r);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref System.Drawing.Point p);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr z,int x,int y,int w,int t,int flags);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int s);
 [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,int m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point p);
 [DllImport("user32.dll")] public static extern void mouse_event(int flags, int x, int y, int data, IntPtr extra);
 [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h,out int id);
 public static void Click(IntPtr h,int p){
     PostMessageW(h,512,0,p-1);
     PostMessageW(h,512,0,p);
     PostMessageW(h,513,1,p);
     PostMessageW(h,514,0,p);
 }
 [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,int msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,int flags);
 [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr h);
 [DllImport("user32.dll")] public static extern uint MapVirtualKeyW(uint vkey,uint code);
}
'@
[void][SaberQA]::SetThreadDpiAwarenessContext(-4)
function Start-SaberTest([string]$file,[switch]$Demo,[string[]]$Reports){
    $options=@{}
    if($Demo){$options.ArgumentList='--demo'}
    if($Reports){
        $options.ArgumentList = ($Reports | ForEach-Object { '"' + (Resolve-Path -LiteralPath $_).Path + '"' }) -join ' '
    }
    $script:app=Start-Process -FilePath $file -WorkingDirectory $env:TEMP -PassThru -WindowStyle Hidden @options
        for($i=0;$i -lt 90;$i++){Start-Sleep -Milliseconds 100;$app.Refresh();if($app.HasExited){throw "App exited $($app.ExitCode)"};$candidate=[SaberQA]::Find($app.Id)
        $bounds=[int[]]::new(4)
        if($candidate -and [SaberQA]::GetClientRect($candidate,$bounds) -and $bounds[2] -gt 400){
            Start-Sleep -Milliseconds 200
            if($candidate -eq [SaberQA]::Find($app.Id)){break}
        }}
    $script:hwnd=[SaberQA]::Find($app.Id)
    if(!$hwnd){throw 'No test window'}
    [void][SaberQA]::ShowWindow($hwnd,4);$script:dpi=[SaberQA]::GetDpiForWindow($hwnd)/96

    Start-Sleep -Milliseconds 600
    $script:hwnd=[SaberQA]::Find($app.Id)
    $script:dpi=[SaberQA]::GetDpiForWindow($hwnd)/96
    "Saber PID $($app.Id), scaling $dpi, bounds $(Get-SaberBounds)"
}
function Get-SaberBounds{
    $r=[int[]]::new(4)
    if(![SaberQA]::GetWindowRect($hwnd,$r)){throw 'No window bounds'}
    $r
}
function Save-SaberView([string]$label,[int]$delay=490){
    Start-Sleep -Milliseconds $delay
    $r=Get-SaberBounds
    $w=$r[2]-$r[0];$height=$r[3]-$r[1]
    $im=[Drawing.Bitmap]::new($w,$height)
    $g=[Drawing.Graphics]::FromImage($im)
    try{
        $dc=$g.GetHdc()
        try{if(![SaberQA]::PrintWindow($hwnd,$dc,2)){throw 'PrintWindow failed'}}finally{$g.ReleaseHdc($dc)}
        $im.Save("$results/$label.png",[Drawing.Imaging.ImageFormat]::Png)
    }finally{$g.Dispose();$im.Dispose()}
}
function Set-SaberBounds([int]$w,[int]$height){
    [void][SaberQA]::SetWindowPos($hwnd,0,0,0,[int]($w*$dpi),[int]($height*$dpi),0x16)
    Start-Sleep -Milliseconds 250
}
function Stop-SaberTest{
    if(!$app.HasExited){
        $app.Refresh()
        if($hwnd){[void][SaberQA]::PostMessageW($hwnd,16,0,0)}else{[void]$app.CloseMainWindow()}
        if(!$app.WaitForExit(4000)){throw "Test process $($app.Id) did not close."}
    }
}

function Send-SaberKey([int]$vk){
    $scan=([SaberQA]::MapVirtualKeyW($vk,0) -shl 16) -bor 1
    [void][SaberQA]::PostMessageW($hwnd,256,$vk,$scan)
    Start-Sleep -Milliseconds 60
    [void][SaberQA]::PostMessageW($hwnd,257,$vk,([long]$scan -bor 3221225472))
    Start-Sleep -Milliseconds 160
}
function Move-SaberPointer([int]$x,[int]$y){
    $pos=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [void][SaberQA]::PostMessageW($hwnd,512,0,$pos)
    Start-Sleep -Milliseconds 70
}
function Invoke-SaberClick([int]$x,[int]$y){
    $pos=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [SaberQA]::Click($hwnd,$pos)
    Start-Sleep -Milliseconds 240
}
