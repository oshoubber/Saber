#Requires -Version 7.0
param([string]$AppFolder=(Join-Path $PSScriptRoot '..\dist'))
$ErrorActionPreference='Stop'
. "$PSScriptRoot/window.ps1"
$exe=(Resolve-Path (Join-Path $AppFolder 'Saber.exe')).Path
$ff=Join-Path $PSScriptRoot '..\target\runtimes\ffmpeg.exe'
$run=Join-Path $results ("smoke-"+[guid]::NewGuid())
New-Item -Type Directory -Path $run | Out-Null
$source=Join-Path $run 'Time + tone.mp4'
& $ff -nostdin -v error -f lavfi -i 'testsrc2=size=640x360:rate=30' -f lavfi -i 'sine=frequency=400:sample_rate=48000' -t 12 -c:v libx264 -g 60 -preset ultrafast -c:a aac -af volume=0.02 $source
if($LASTEXITCODE){throw 'Fixture creation failed'}
$original=(Get-FileHash -LiteralPath $source).Hash
function Wait-SaberClip([string]$name){
    $dest=Join-Path $run $name
    for($i=0;$i -lt 100;$i++){
        if(Test-Path -LiteralPath $dest){
            & $ff -v error -xerror -i $dest -f null -
            if($LASTEXITCODE){throw "Cannot decode $name"}
            "Decoded $name"
            Start-Sleep -Milliseconds 720
            return
        }
        Start-Sleep -Milliseconds 100
    }
    Save-SaberView failed
    throw "Missing $name"
}
try{
    Start-SaberTest $exe -Reports $source
    Start-Sleep -Milliseconds 640
    Send-SaberKey 69
    Start-Sleep -Milliseconds 350
    Send-SaberKey 13
    Wait-SaberClip 'Time + tone - clip.mp4'
    foreach($track in '0:v','0:a'){
        $expected=& $ff -v error -i $source -map $track -c copy -f hash -
        $copied=& $ff -v error -i (Join-Path $run 'Time + tone - clip.mp4') -map $track -c copy -f hash -
        if(!$expected -or $copied -ne $expected){throw "Changed $track stream"}
        "Original $track packets match $expected"
    }
    Send-SaberKey 39
    Send-SaberKey 190
    Send-SaberKey 67
    Send-SaberKey 39
    Send-SaberKey 67
    Send-SaberKey 69
    Start-Sleep -Milliseconds 300
    Invoke-SaberClick 837 256
    Start-Sleep -Milliseconds 375
    Invoke-SaberClick 766 325
    Invoke-SaberClick 790 607
    Start-Sleep -Milliseconds 250
    Send-SaberKey 13
    Wait-SaberClip 'Time + tone - clip.mkv'
    $decoded=& $ff -v error -i (Join-Path $run 'Time + tone - clip.mkv') -map 0:v -f hash -
    $expected=& $ff -v error -i $source -vf 'trim=start_frame=151:end_frame=301' -an -f hash -
    if(!$decoded -or $decoded -ne $expected){throw 'Decoded frames do not match'}
    "Lossless frames 151 to 300 match $decoded"
    Send-SaberKey 69
    Start-Sleep -Milliseconds 350
    Invoke-SaberClick 503 404
    Invoke-SaberClick 843 455
    Send-SaberKey 13
    Wait-SaberClip 'Time + tone - clip (2).mp4'
    $half=Join-Path $run 'Time + tone - clip (2).mp4'
    $details=& $ff -hide_banner -i $half -frames:v 1 -f null - 2>&1 | Out-String
    if($details -notmatch 'Video: h264.+320x180'){throw "Wrong scale or codec $details"}
    if($details -match 'Stream #0:[^\r\n]+Audio:'){throw 'Unexpected audio in muted output'}
    "Half size 320x180, silent"
    Send-SaberKey 69
    Start-Sleep -Milliseconds 350
    Invoke-SaberClick 837 256
    Start-Sleep -Milliseconds 375
    Invoke-SaberClick 843 235
    Invoke-SaberClick 790 607
    Start-Sleep -Milliseconds 250
    Send-SaberKey 13
    Wait-SaberClip 'Time + tone - audio.m4a'
    $audio=Join-Path $run 'Time + tone - audio.m4a'
    $details=& $ff -hide_banner -i $audio -frames:a 1 -f null - 2>&1 | Out-String
    if($details -notmatch 'Audio: aac' -or $details -match 'Stream #0:[^\r\n]+Video:'){throw 'Expected an audio-only AAC track'}
    if((Get-FileHash $source).Hash -ne $original){throw 'Source modified'}
    "Original intact. Test files are in $run"
}finally{if($app){Stop-SaberTest}}
