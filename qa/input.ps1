#Requires -Version 7.0
# Run after package.ps1, using app-local test data only.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/window.ps1"
Push-Location (Resolve-Path "$PSScriptRoot\..")
try{
    cargo build --release --locked --features qa
    if($LASTEXITCODE){throw 'QA build failed'}
    $run=Join-Path $results ("gestures-"+[guid]::NewGuid())
    New-Item -Type Directory -Path $run | Out-Null
    New-Item -Type Directory -Path "$run\engines" | Out-Null
    Copy-Item -LiteralPath 'dist\engines\ffmpeg.exe' -Destination "$run\engines"
    Copy-Item -LiteralPath 'target\release\Snipma.exe' -Destination "$run\Interaction.exe"
    $env:SNIPMA_SAMPLE=Join-Path $run 'Markers.mp4'
    & .\dist\engines\ffmpeg.exe -v error -f lavfi -i testsrc2=size=640x360:rate=30 -t 14 -c:v libx264 -preset ultrafast $env:SNIPMA_SAMPLE
    if($LASTEXITCODE){throw 'Fixture creation failed'}
    $env:LOCALAPPDATA=Join-Path $run 'test-profile'
    $env:Path="$pwd\dist;$env:Path"
    $app=Start-Process -FilePath "$run\Interaction.exe" -WorkingDirectory $run -WindowStyle Hidden -PassThru
    for($n=0;$n -lt 60 -and !$app.HasExited;$n++){
        $hwnd=[SnipmaQA]::Find($app.Id)
        if($hwnd){break}
        Start-Sleep -Milliseconds 50
    }
    if(!$hwnd){throw 'Missing offscreen window'}
    [void][SnipmaQA]::ShowWindow($hwnd,4)
    for($n=0;$n -lt 240 -and !$app.HasExited;$n++){
        [void][SnipmaQA]::PostMessageW($hwnd,512,0,100+$n)
        Start-Sleep -Milliseconds 30
    }
    if(!$app.WaitForExit(2500)){Stop-SnipmaTest}
    Get-Content "$run\interaction.log"
    if(!(Select-String -LiteralPath "$run\interaction.log" -Pattern 'step=191 .*receipt=true err=None' -Quiet)){
        throw 'Quick export did not finish'
    }
}finally{Pop-Location}
