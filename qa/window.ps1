$ErrorActionPreference='Stop'
$results=Join-Path $PSScriptRoot '..\target\qa-snip1'
New-Item -ItemType Directory -Force -Path $results | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class SnipmaQA {
 public delegate bool Visit(IntPtr h,IntPtr n);
 [DllImport("user32.dll")] public static extern bool EnumWindows(Visit cb, IntPtr n);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, System.Text.StringBuilder b,int n);
 public static IntPtr Find(int pid){
    IntPtr result=IntPtr.Zero;
    EnumWindows((h,n)=>{int id=0;GetWindowThreadProcessId(h,out id); if(id==pid){var b=new System.Text.StringBuilder(4096);GetWindowTextW(h,b,4096);if(b.ToString().StartsWith("Snipma")){result=h;return false;}}return true;},IntPtr.Zero);return result;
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
[void][SnipmaQA]::SetThreadDpiAwarenessContext(-4)
function Start-SnipmaTest([string]$file,[switch]$Demo,[string[]]$Reports){
    $options=@{}
    if($Demo){$options.ArgumentList='--demo'}
    if($Reports){
        $options.ArgumentList = ($Reports | ForEach-Object { '"' + (Resolve-Path -LiteralPath $_).Path + '"' }) -join ' '
    }
    $script:app=Start-Process -FilePath $file -WorkingDirectory $env:TEMP -PassThru -WindowStyle Hidden @options
        for($i=0;$i -lt 90;$i++){Start-Sleep -Milliseconds 100;$app.Refresh();if($app.HasExited){throw "App exited $($app.ExitCode)"};if([SnipmaQA]::Find($app.Id)){break}}
    $script:hwnd=[SnipmaQA]::Find($app.Id)
    if(!$hwnd){throw 'No test window'}
    [void][SnipmaQA]::ShowWindow($hwnd,4);$script:dpi=[SnipmaQA]::GetDpiForWindow($hwnd)/96

    Start-Sleep -Milliseconds 600
    "Snipma PID $($app.Id), scaling $dpi, bounds $(Get-SnipmaBounds)"
}
function Get-SnipmaBounds{
    $r=[int[]]::new(4)
    if(![SnipmaQA]::GetWindowRect($hwnd,$r)){throw 'No window bounds'}
    $r
}
function Save-SnipmaView([string]$label,[int]$delay=490){
    Start-Sleep -Milliseconds $delay
    $r=Get-SnipmaBounds
    $w=$r[2]-$r[0];$height=$r[3]-$r[1]
    $im=[Drawing.Bitmap]::new($w,$height)
    $g=[Drawing.Graphics]::FromImage($im)
    try{
        $dc=$g.GetHdc()
        try{if(![SnipmaQA]::PrintWindow($hwnd,$dc,2)){throw 'PrintWindow failed'}}finally{$g.ReleaseHdc($dc)}
        $im.Save("$results/$label.png",[Drawing.Imaging.ImageFormat]::Png)
    }finally{$g.Dispose();$im.Dispose()}
}
function Set-SnipmaBounds([int]$w,[int]$height){
    [void][SnipmaQA]::SetWindowPos($hwnd,0,0,0,[int]($w*$dpi),[int]($height*$dpi),0x16)
    Start-Sleep -Milliseconds 250
}
function Stop-SnipmaTest{
    if(!$app.HasExited){
        $app.Refresh()
        if($hwnd){[void][SnipmaQA]::PostMessageW($hwnd,16,0,0)}else{[void]$app.CloseMainWindow()}
        if(!$app.WaitForExit(4000)){throw "Test process $($app.Id) did not close."}
    }
}

function Send-SnipmaKey([int]$vk){
    $scan=([SnipmaQA]::MapVirtualKeyW($vk,0) -shl 16) -bor 1
    [void][SnipmaQA]::PostMessageW($hwnd,256,$vk,$scan)
    Start-Sleep -Milliseconds 60
    [void][SnipmaQA]::PostMessageW($hwnd,257,$vk,([long]$scan -bor 3221225472))
    Start-Sleep -Milliseconds 160
}
function Move-SnipmaPointer([int]$x,[int]$y){
    $pos=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [void][SnipmaQA]::PostMessageW($hwnd,512,0,$pos)
    Start-Sleep -Milliseconds 70
}
function Invoke-SnipmaClick([int]$x,[int]$y){
    $pos=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [SnipmaQA]::Click($hwnd,$pos)
    Start-Sleep -Milliseconds 240
}
