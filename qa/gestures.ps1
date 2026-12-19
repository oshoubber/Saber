function Send-SnipmaPointer([int]$msg,[int]$x,[int]$y,[int]$flags){
    $point=([int]($y*$dpi) -shl 16) -bor [int]($x*$dpi)
    [void][SnipmaQA]::PostMessageW($hwnd,$msg,$flags,$point)
}
function Send-SnipmaDrag([int]$x,[int]$to,[int]$y){
    Send-SnipmaPointer 512 ($x+1) $y 0
    Send-SnipmaPointer 512 $x $y 0
    Start-Sleep -Milliseconds 130
    Send-SnipmaPointer 513 $x $y 1
    Start-Sleep -Milliseconds 85
    for($i=1;$i -le 14;$i++){
        Send-SnipmaPointer 512 ([int]($x+($to-$x)*$i/14)) $y 1
        Start-Sleep -Milliseconds 27
        if($i -eq 7){Save-SnipmaView "mid-$x" 80}
    }
    Send-SnipmaPointer 514 $to $y 0
    Start-Sleep -Milliseconds 320
}
