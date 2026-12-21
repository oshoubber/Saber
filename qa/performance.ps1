param([string]$Executable,[string]$Video)
. "$PSScriptRoot/window.ps1"
function Measure-Saber([string]$name,[switch]$Sweep){
    $app.Refresh()
    $seconds=$app.TotalProcessorTime.TotalSeconds
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $mon=Join-Path $env:ProgramFiles 'NVIDIA Corporation\FrameViewSDK\bin\PresentMon_x64.exe'
    $file=Join-Path (Resolve-Path $results).Path "p-$name.csv"
    if(Test-Path $mon){
        $helper=Start-Process -WindowStyle Hidden -FilePath $mon -ArgumentList "--process_id $($app.Id) --timed 3 --terminate_after_timed --session_name SaberQA$($app.Id) --no_console_stats --output_file ""$file""" -PassThru
    }
    $counter=Get-Counter "\GPU Engine(pid_$($app.Id)_*engtype_3D)\Utilization Percentage" -ErrorAction SilentlyContinue
    while($watch.Elapsed.TotalSeconds -lt 3.4){
        if($Sweep){
            $x=418+[int](132*[math]::Sin($watch.Elapsed.TotalSeconds*9))
            $point=([int](270*$dpi) -shl 16) -bor [int]($x*$dpi)
            [void][SaberQA]::PostMessageW($hwnd,512,0,$point)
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
    Start-SaberTest (Resolve-Path $Executable)
    Save-SaberView final-home
    Measure-Saber idle
    Measure-Saber passive -Sweep
    Stop-SaberTest
    Start-SaberTest (Resolve-Path $Executable) -Reports $Video
    Send-SaberKey 77
    Send-SaberKey 190
    Send-SaberKey 67
    Send-SaberKey 39
    Send-SaberKey 67
    Save-SaberView final-editor
    Measure-Saber paused
    Measure-Saber loaded-sweep -Sweep
    Send-SaberKey 32
    Measure-Saber playback
    Send-SaberKey 32
    Send-SaberKey 69
    Save-SaberView final-export
    Send-SaberKey 13
    Save-SaberView final-receipt 900
}finally{if($app){Stop-SaberTest}}
