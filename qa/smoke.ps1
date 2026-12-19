#Requires -Version 7.0
param([string]$AppFolder=(Join-Path $PSScriptRoot '..\dist'))
$ErrorActionPreference='Stop'
. "$PSScriptRoot/window.ps1"
$exe=(Resolve-Path (Join-Path $AppFolder 'Snipma.exe')).Path
$ff=Join-Path (Split-Path $exe) 'engines\ffmpeg.exe'
$run=Join-Path $results ("smoke-"+[guid]::NewGuid())
New-Item -Type Directory -Path $run | Out-Null
$source=Join-Path $run 'Time + tone.mp4'
& $ff -nostdin -v error -f lavfi -i 'testsrc2=size=640x360:rate=30' -f lavfi -i 'sine=frequency=400:sample_rate=48000' -t 12 -c:v libx264 -g 60 -preset ultrafast -c:a aac -af volume=0.02 $source
if($LASTEXITCODE){throw 'Fixture creation failed'}
$original=(Get-FileHash -LiteralPath $source).Hash
function Wait-SnipmaClip([string]$name){
    $dest=Join-Path $run $name
    for($i=0;$i -lt 100;$i++){
        if(Test-Path -LiteralPath $dest){
            & $ff -v error -xerror -i $dest -f null -
            if($LASTEXITCODE){throw "Cannot decode $name"}
            "Decoded $name"
            Start-Sleep -Milliseconds 360
            return
        }
        Start-Sleep -Milliseconds 100
    }
    Save-SnipmaView failed
    throw "Missing $name"
}
try{
    Start-SnipmaTest $exe -Reports $source
    Start-Sleep -Milliseconds 640
    Send-SnipmaKey 69
    Start-Sleep -Milliseconds 350
    Send-SnipmaKey 13
    Wait-SnipmaClip 'Time + tone - clip.mp4'
    foreach($track in '0:v','0:a'){
        $expected=& $ff -v error -i $source -map $track -c copy -f hash -
        $copied=& $ff -v error -i (Join-Path $run 'Time + tone - clip.mp4') -map $track -c copy -f hash -
        if(!$expected -or $copied -ne $expected){throw "Changed $track stream"}
        "Original $track packets match $expected"
    }
    Send-SnipmaKey 39
    Send-SnipmaKey 190
    Send-SnipmaKey 67
    Send-SnipmaKey 39
    Send-SnipmaKey 67
    Send-SnipmaKey 69
    Start-Sleep -Milliseconds 300
    Invoke-SnipmaClick 837 256
    Start-Sleep -Milliseconds 200
    Invoke-SnipmaClick 766 325
    Invoke-SnipmaClick 790 607
    Start-Sleep -Milliseconds 250
    Send-SnipmaKey 13
    Wait-SnipmaClip 'Time + tone - clip.mkv'
    $decoded=& $ff -v error -i (Join-Path $run 'Time + tone - clip.mkv') -map 0:v -f hash -
    $expected=& $ff -v error -i $source -vf 'trim=start_frame=151:end_frame=301' -an -f hash -
    if(!$decoded -or $decoded -ne $expected){throw 'Decoded frames do not match'}
    "Lossless frames 151 to 300 match $decoded"
    Send-SnipmaKey 69
    Start-Sleep -Milliseconds 350
    Invoke-SnipmaClick 503 404
    Invoke-SnipmaClick 843 455
    Send-SnipmaKey 13
    Wait-SnipmaClip 'Time + tone - clip (2).mp4'
    $half=Join-Path $run 'Time + tone - clip (2).mp4'
    $details=& $ff -hide_banner -i $half -frames:v 1 -f null - 2>&1 | Out-String
    if($details -notmatch 'Video: h264.+320x180'){throw "Wrong scale or codec $details"}
    if($details -match 'Stream #0:[^\r\n]+Audio:'){throw 'Unexpected audio in muted output'}
    "Half size 320x180, silent"
    Send-SnipmaKey 69
    Start-Sleep -Milliseconds 350
    Invoke-SnipmaClick 837 256
    Start-Sleep -Milliseconds 200
    Invoke-SnipmaClick 843 235
    Invoke-SnipmaClick 790 607
    Start-Sleep -Milliseconds 250
    Send-SnipmaKey 13
    Wait-SnipmaClip 'Time + tone - audio.m4a'
    $audio=Join-Path $run 'Time + tone - audio.m4a'
    $details=& $ff -hide_banner -i $audio -frames:a 1 -f null - 2>&1 | Out-String
    if($details -notmatch 'Audio: aac' -or $details -match 'Stream #0:[^\r\n]+Video:'){throw 'Expected an audio-only AAC track'}
    if((Get-FileHash $source).Hash -ne $original){throw 'Source modified'}
    "Original intact. Test files are in $run"
}finally{if($app){Stop-SnipmaTest}}
