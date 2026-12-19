param([Parameter(Mandatory)][string]$Executable,[switch]$Drag)
. "$PSScriptRoot/window.ps1"
$back=[Windows.Forms.Form]::new()
$back.FormBorderStyle='None'
$back.ShowInTaskbar=$false
function Save-SnipmaCorners($label){
    $r=Get-SnipmaBounds
    $w=$r[2]-$r[0]; $height=$r[3]-$r[1]
    if($w -lt 900 -or $height -lt 620){throw 'Window not ready'}
    # Equal sizes alone miss a shadow that shifts both client edges down by one pixel.
    $client=[int[]]::new(4)
    if(![SnipmaQA]::GetClientRect($hwnd,$client)){throw 'Missing client bounds'}
    foreach($n in 0,2){
        $point=[Drawing.Point]::new($client[$n],$client[$n+1])
        if(![SnipmaQA]::ClientToScreen($hwnd,[ref]$point) -or $point.X -ne $r[$n] -or $point.Y -ne $r[$n+1]){
            throw "$label client corner $point differs from window $($r[$n]),$($r[$n+1])"
        }
    }
    $back.Bounds=[Drawing.Rectangle]::new($r[0]-16,$r[1]-16,$w+32,$height+32)
    $back.TopMost=$true
    $back.Show()
    [void][SnipmaQA]::SetWindowPos($hwnd,-1,0,0,0,0,0x43)
    [void][SnipmaQA]::SetWindowPos($back.Handle,$hwnd,$r[0]-16,$r[1]-16,$w+32,$height+32,0x50)
    foreach($shade in 234,41){
        $back.BackColor=[Drawing.Color]::FromArgb($shade,$shade,$shade)
        Save-SnipmaCutouts "$label-$shade" $r $w $height $shade
    }
}
function Save-SnipmaCutouts($label,$r,$w,$height,$shade){
    $back.Refresh()
    [Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 350
    $im=[Drawing.Bitmap]::new(128,128)
    $g=[Drawing.Graphics]::FromImage($im)
    $errors=@()
    $offset=[int][Math]::Floor(6*$dpi)
    try {
    foreach($j in 0,1){
        foreach($i in 0,1){
            $x=$r[0]-12+($w-40)*$i
            $y=$r[1]-12+($height-40)*$j
            $g.CopyFromScreen($x,$y,64*$i,64*$j,[Drawing.Size]::new(64,64))
            $cx=12+103*$i
            $cy=12+103*$j
            foreach($pixel in @(@($cx,$cy),@(($cx+(1-2*$i)*$offset),$cy),@($cx,($cy+(1-2*$j)*$offset)))){
                $pt=$im.GetPixel($pixel[0],$pixel[1])
                if(@($pt.R,$pt.G,$pt.B) | Where-Object {[Math]::Abs([int]$_-$shade) -gt 6}){
                    $errors+="cutout $pixel has $pt"
                }
            }
        }
    }
    $im.Save("$results/$label.png",[Drawing.Imaging.ImageFormat]::Png)
    } finally { $g.Dispose(); $im.Dispose() }
    if($errors){throw "$label background $shade, $errors"}
    "$label ${w}x${height} DPI=$([SnipmaQA]::GetDpiForWindow($hwnd)) all corners clear"
}

function Test-SnipmaBorders {
    $r=Get-SnipmaBounds
    $w=$r[2]-$r[0];$height=$r[3]-$r[1]
    $wx=[int]($w/2);$hy=[int]($height/2)
    $targets=@(@(4,$hy,10,-25,0),@(($w-4),$hy,11,25,0),@($wx,4,12,0,-25),@(6,6,13,-25,-25),@(($w-6),6,14,25,-25),@($wx,($height-4),15,0,25),@(6,($height-6),16,-25,25),@(($w-6),($height-6),17,25,25),@(362,37,2,25,25))
    foreach($point in $targets){
        $x=$r[0]+$point[0];$y=$r[1]+$point[1]
        $hit=[SnipmaQA]::SendMessageW($hwnd,0x84,0,(($y -shl 16) -bor $x))
        if($hit -ne $point[2]){throw "Hit $hit at $x $y, expected $($point[2])"}
        if(!$Drag){"WM_NCHITTEST=$hit";continue}
        [void][SnipmaQA]::SetCursorPos($x,$y)
        Start-Sleep -Milliseconds 95
        if([SnipmaQA]::WindowFromPoint([Drawing.Point]::new($x,$y)) -ne $hwnd){throw 'Window obscured'}
        $p=[Windows.Forms.Cursor]::Position
        if([math]::Abs($p.X-$x)+[math]::Abs($p.Y-$y) -gt 4){throw 'Pointer in use'}
        $cur=[SnipmaQA]::SendMessageW($hwnd,0x20,$hwnd,((512 -shl 16) -bor $hit.ToInt32()))
        if ($hit -eq 2){[SnipmaQA]::mouse_event(2,0,0,0,0)}else{[void][SnipmaQA]::PostMessageW($hwnd,0xA1,$hit,(($y -shl 16) -bor $x))}
        Start-Sleep -Milliseconds 100
        for($j=1;$j -le 5;$j++){
            [void][SnipmaQA]::SetCursorPos($x+[int]($point[3]*$j/5),$y+[int]($point[4]*$j/5))
            Start-Sleep -Milliseconds 25
        }
        if($hit -eq 2){[SnipmaQA]::mouse_event(4,0,0,0,0)}else{[void][SnipmaQA]::PostMessageW($hwnd,514,0,0)}
        Start-Sleep -Milliseconds 170
        $end=Get-SnipmaBounds
        "Hit $hit cursor handled=$cur drag from $r to $end"
        [void][SnipmaQA]::SetWindowPos($hwnd,0,$r[0],$r[1],$w,$height,20)
        Start-Sleep -Milliseconds 110
    }
}
function Save-SnipmaIcon([string]$label,[Drawing.Icon]$icon){
    $bmp=$icon.ToBitmap()
    $bmp.Save("$results/$label.png",[Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
Start-SnipmaTest (Resolve-Path -LiteralPath $Executable)
$old=[Windows.Forms.Cursor]::Position
try{
    $fileIcon=[Drawing.Icon]::ExtractAssociatedIcon($app.Path)
    Save-SnipmaIcon explorer $fileIcon
    $fileIcon.Dispose()
    foreach($n in 0,1){
        $ic=[SnipmaQA]::SendMessageW($hwnd,127,$n,0)
        "Window icon $n = $ic"
        if($ic){Save-SnipmaIcon "running$n" ([Drawing.Icon]::FromHandle($ic))}
    }
    Save-SnipmaCorners startup
    Set-SnipmaBounds 988 651
    Save-SnipmaCorners resized
    [void][SnipmaQA]::PostMessageW($hwnd,0xA3,2,0)
    Start-Sleep -Milliseconds 430
    "Maximized via caption = $([SnipmaQA]::IsZoomed($hwnd))"
    if([SnipmaQA]::IsZoomed($hwnd)){
        [void][SnipmaQA]::PostMessageW($hwnd,0xA3,2,0)
        Start-Sleep -Milliseconds 450
    }
    Save-SnipmaCorners restored
    $back.Hide()
    [void][SnipmaQA]::SetWindowPos($hwnd,-2,0,0,0,0,0x13)
    [void][SnipmaQA]::SetForegroundWindow($hwnd)
    try{Test-SnipmaBorders}catch{Write-Warning $_}
    Invoke-SnipmaClick (988-119) 36
    Start-Sleep -Milliseconds 350
    "Minimized = $([SnipmaQA]::IsIconic($hwnd))"
    [void][SnipmaQA]::ShowWindow($hwnd,9)
    Start-Sleep -Milliseconds 500
    "Restored = $(-not [SnipmaQA]::IsIconic($hwnd))"
    Set-SnipmaBounds 1430 845
    Move-SnipmaPointer 100 489
    Save-SnipmaView wide
    Invoke-SnipmaClick (1430-33) 36
    "Closed = $($app.WaitForExit(2000))"
}finally{
    $back.Dispose();Stop-SnipmaTest
    if($Drag){[void][SnipmaQA]::SetCursorPos($old.X,$old.Y)}
}
