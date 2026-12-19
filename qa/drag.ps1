param([string]$Executable,[string]$Video)
. "$PSScriptRoot/window.ps1"
function Invoke-SnipmaDrag([int]$x,[int]$to,[int]$y){
    $bounds=Get-SnipmaBounds
    $start=$bounds[0]+[int]($x*$dpi);$top=$bounds[1]+[int]($y*$dpi)
    [void][SnipmaQA]::SetCursorPos($start,$top)
    Start-Sleep -Milliseconds 400
    $p=[Windows.Forms.Cursor]::Position
    "Drag target $start $top | current $p | expected $hwnd | actual $([SnipmaQA]::WindowFromPoint($p))"
    if([math]::Abs($p.X-$start)+[math]::Abs($p.Y-$top) -gt 3 -or [SnipmaQA]::WindowFromPoint($p) -ne $hwnd){throw 'Test window is obscured'}
    [SnipmaQA]::mouse_event(2,0,0,0,0)
    try{
        Start-Sleep -Milliseconds 80
        for($i=1;$i -le 14;$i++){
            [void][SnipmaQA]::SetCursorPos($start+[int](($to-$x)*$dpi*$i/14),$top)
            Start-Sleep -Milliseconds 25
        }
    }finally{[SnipmaQA]::mouse_event(4,0,0,0,0)}
    Start-Sleep -Milliseconds 270
}
$old=[Windows.Forms.Cursor]::Position
try{
    Start-SnipmaTest (Resolve-Path $Executable) -Reports $Video
    [void][SnipmaQA]::SetWindowPos($hwnd,-1,0,0,0,0,0x43)
    [void][SnipmaQA]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 450
    Invoke-SnipmaDrag 54 325 671
    Invoke-SnipmaDrag 1126 865 671
    Save-SnipmaView native_drag
    Send-SnipmaKey 77
    Send-SnipmaKey 80
    Save-SnipmaView native_preview
} finally {
    [void][SnipmaQA]::SetCursorPos($old.X,$old.Y)
    if($app){Stop-SnipmaTest}
}
