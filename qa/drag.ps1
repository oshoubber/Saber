param([string]$Executable,[string]$Video)
. "$PSScriptRoot/window.ps1"
function Invoke-SaberDrag([int]$x,[int]$to,[int]$y){
    $bounds=Get-SaberBounds
    $start=$bounds[0]+[int]($x*$dpi);$top=$bounds[1]+[int]($y*$dpi)
    [void][SaberQA]::SetCursorPos($start,$top)
    Start-Sleep -Milliseconds 400
    $p=[Windows.Forms.Cursor]::Position
    "Drag target $start $top | current $p | expected $hwnd | actual $([SaberQA]::WindowFromPoint($p))"
    if([math]::Abs($p.X-$start)+[math]::Abs($p.Y-$top) -gt 3 -or [SaberQA]::WindowFromPoint($p) -ne $hwnd){throw 'Test window is obscured'}
    [SaberQA]::mouse_event(2,0,0,0,0)
    try{
        Start-Sleep -Milliseconds 80
        for($i=1;$i -le 14;$i++){
            [void][SaberQA]::SetCursorPos($start+[int](($to-$x)*$dpi*$i/14),$top)
            Start-Sleep -Milliseconds 25
        }
    }finally{[SaberQA]::mouse_event(4,0,0,0,0)}
    Start-Sleep -Milliseconds 270
}
$old=[Windows.Forms.Cursor]::Position
try{
    Start-SaberTest (Resolve-Path $Executable) -Reports $Video
    [void][SaberQA]::SetWindowPos($hwnd,-1,0,0,0,0,0x43)
    [void][SaberQA]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 450
    Invoke-SaberDrag 54 325 671
    Invoke-SaberDrag 1126 865 671
    Save-SaberView native_drag
    Send-SaberKey 77
    Send-SaberKey 80
    Save-SaberView native_preview
} finally {
    [void][SaberQA]::SetCursorPos($old.X,$old.Y)
    if($app){Stop-SaberTest}
}
