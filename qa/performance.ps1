param([string]$Executable,[string]$Video)
. "$PSScriptRoot/window.ps1"
function Measure-Snipma([string]$name,[switch]$Sweep){
    $app.Refresh()
    $seconds=$app.TotalProcessorTime.TotalSeconds
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $mon=Join-Path $env:ProgramFiles 'NVIDIA Corporation\FrameViewSDK\bin\PresentMon_x64.exe'
    $file=Join-Path (Resolve-Path $results).Path "p-$name.csv"
    if(Test-Path $mon){
        $helper=Start-Process -WindowStyle Hidden -FilePath $mon -ArgumentList "--process_id $($app.Id) --timed 3 --terminate_after_timed --session_name SnipmaQA$($app.Id) --no_console_stats --output_file ""$file""" -PassThru
    }
    $counter=Get-Counter "\GPU Engine(pid_$($app.Id)_*engtype_3D)\Utilization Percentage" -ErrorAction SilentlyContinue
    while($watch.Elapsed.TotalSeconds -lt 3.4){
        if($Sweep){
            $x=418+[int](132*[math]::Sin($watch.Elapsed.TotalSeconds*9))
            $point=([int](270*$dpi) -shl 16) -bor [int]($x*$dpi)
            [void][SnipmaQA]::PostMessageW($hwnd,512,0,$point)
        }
        Start-Sleep -Milliseconds 10
    }
    $app.Refresh()
    $cpu=100*($app.TotalProcessorTime.TotalSeconds-$seconds)/$watch.Elapsed.TotalSeconds
    $gpu=($counter.CounterSamples|Measure-Object CookedValue -Sum).Sum
    if($helper){[void]$helper.WaitForExit(1800)}
    $presents=if(Test-Path $file){@(Import-Csv $file).Count}else{"unavailable"}
    "$name CPU (one core) $([math]::Round($cpu,2))%   working set $([math]::Round($app.WorkingSet64/1MB,1)) MiB   3D $gpu%   present count $presents"
}
try{
    Start-SnipmaTest (Resolve-Path $Executable)
    Save-SnipmaView final-home
    Measure-Snipma idle
    Measure-Snipma passive -Sweep
    Stop-SnipmaTest
    Start-SnipmaTest (Resolve-Path $Executable) -Reports $Video
    Send-SnipmaKey 77
    Send-SnipmaKey 190
    Send-SnipmaKey 67
    Send-SnipmaKey 39
    Send-SnipmaKey 67
    Save-SnipmaView final-editor
    Measure-Snipma paused
    Measure-Snipma loaded-sweep -Sweep
    Send-SnipmaKey 32
    Measure-Snipma playback
    Send-SnipmaKey 32
    Send-SnipmaKey 69
    Save-SnipmaView final-export
    Send-SnipmaKey 13
    Save-SnipmaView final-receipt 900
}finally{if($app){Stop-SnipmaTest}}
