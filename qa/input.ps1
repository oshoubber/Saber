#Requires -Version 7.0
# Run after package.ps1, using app-local test data only.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/window.ps1"
Push-Location (Resolve-Path "$PSScriptRoot\..")
try{
    $run=Join-Path $results ("gestures-"+[guid]::NewGuid())
    .\package.ps1 -QA -OutputFile "$run\Interaction.exe"
    $env:SABER_SAMPLE=Join-Path $run 'Markers.mp4'
    & .\target\runtimes\ffmpeg.exe -v error -f lavfi -i testsrc2=size=640x360:rate=30 -t 14 -c:v libx264 -preset ultrafast $env:SABER_SAMPLE
    if($LASTEXITCODE){throw 'Fixture creation failed'}
    $env:LOCALAPPDATA=Join-Path $run 'test-profile'

    $app=Start-Process -FilePath "$run\Interaction.exe" -WorkingDirectory $run -WindowStyle Hidden -PassThru
    for($n=0;$n -lt 60 -and !$app.HasExited;$n++){
        $hwnd=[SaberQA]::Find($app.Id)
        if($hwnd){break}
        Start-Sleep -Milliseconds 50
    }
    if(!$hwnd){throw 'Missing offscreen window'}
    [void][SaberQA]::ShowWindow($hwnd,4)
    for($n=0;$n -lt 240 -and !$app.HasExited;$n++){
        [void][SaberQA]::PostMessageW($hwnd,512,0,100+$n)
        Start-Sleep -Milliseconds 30
    }
    if(!$app.WaitForExit(2500)){Stop-SaberTest}
    Get-Content "$run\interaction.log"
    if(!(Select-String -LiteralPath "$run\interaction.log" -Pattern 'step=191 .*receipt=true err=None' -Quiet)){
        throw 'Quick export did not finish'
    }
}finally{Pop-Location}
