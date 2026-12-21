function Send-SaberPointer([int]$msg,[int]$x,[int]$y,[int]$flags){
    $point=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [void][SaberQA]::PostMessageW($hwnd,$msg,$flags,$point)
}
function Send-SaberDrag([int]$x,[int]$to,[int]$y){
    Send-SaberPointer 512 ($x+1) $y 0
    Send-SaberPointer 512 $x $y 0
    Start-Sleep -Milliseconds 130
    Send-SaberPointer 513 $x $y 1
    Start-Sleep -Milliseconds 85
    for($i=1;$i -le 14;$i++){
        Send-SaberPointer 512 ([int]($x+($to-$x)*$i/14)) $y 1
        Start-Sleep -Milliseconds 27
        if($i -eq 7){Save-SaberView "mid-$x" 80}
    }
    Send-SaberPointer 514 $to $y 0
    Start-Sleep -Milliseconds 320
}
