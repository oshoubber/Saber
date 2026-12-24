#Requires -Version 7.0
# Run after package.ps1 -QA. The window and settings are isolated from the user's session.
param([Parameter(Mandatory)][string]$Executable)
. "$PSScriptRoot/window.ps1"
$exe = (Resolve-Path -LiteralPath $Executable).Path
$ff = (Resolve-Path -LiteralPath "$PSScriptRoot\..\target\runtimes\ffmpeg.exe").Path
$run = Join-Path $results ("frost-" + [guid]::NewGuid())
$previous = $env:LOCALAPPDATA
$testBefore = $env:SABER_FROST_TEST
function Save-FrostFrame([string]$name) {
    Start-Sleep -Milliseconds 280
    Send-SaberKey 119 # F8 reads the final GL frame in the QA build.
    $path = Join-Path $run 'frame.ppm'
    for ($i=0; $i -lt 60 -and !(Test-Path -LiteralPath $path); $i++) { Start-Sleep -Milliseconds 65 }
    if (!(Test-Path -LiteralPath $path)) { throw "Missing frame for $name. Use a QA build." }
    & $ff -loglevel error -nostdin -i $path -frames:v 1 "$run\$name.png"
    if ($LASTEXITCODE) { throw "Could not save $name" }
    [IO.File]::Delete($path)
}
function Measure-FrostEdge([string]$name) {
    # A green/yellow boundary in testsrc2 crosses empty space below the motion row.
    # Compare both the transmitted color and the steepest four-point transition.
    $image = [Drawing.Bitmap]::FromFile("$run\$name.png")
    try {
        $scale = $image.Width / 1180
        $red = foreach ($x in 405..492) { $image.GetPixel([int]($x*$scale), [int](378*$scale)).R }
        $peak = 0
        for ($i=4; $i -lt $red.Count; $i++) {
            $peak = [Math]::Max($peak, ([int]$red[$i] - $red[$i-4]))
        }
        $range = $red[-1] - $red[0]
        if ($range -lt 6) { throw "$name lost the underlying video colors" }
        return $peak / $range
    } finally { $image.Dispose() }
}
try {
    $env:SABER_FROST_TEST = $run
    $env:LOCALAPPDATA = Join-Path $run 'profile'
    [void][IO.Directory]::CreateDirectory("$env:LOCALAPPDATA\Saber")
    $settings = "$env:LOCALAPPDATA\Saber\settings.txt"
    Set-Content -LiteralPath $settings -Value '0 0'
    & $ff -nostdin -v error -f lavfi -i 'testsrc2=size=1280x720:rate=30' -t 4 -c:v libx264 -preset ultrafast "$run\bars.mp4"
    if ($LASTEXITCODE) { throw 'Test video failed' }
    Start-SaberTest $exe -Reports @("$run\bars.mp4")
    Set-SaberBounds 1180 790
    Start-Sleep -Milliseconds 1000
    Send-SaberKey 83 # Settings
    Save-FrostFrame clear
    Send-SaberKey 65 # Press the thumb
    Send-SaberKey 66 # Drag to the midpoint
    Save-FrostFrame mid
    if ((Get-Content $settings) -ne '0 0') { throw 'Saved before release' }
    Send-SaberKey 68 # Release at Matte
    Save-FrostFrame matte
    if ((Get-Content $settings) -ne '100 0') { throw 'Did not save on release' }
    Send-SaberKey 27
    Send-SaberKey 69
    Save-FrostFrame export
    Stop-SaberTest
    $clear = Measure-FrostEdge clear
    $mid = Measure-FrostEdge mid
    $matte = Measure-FrostEdge matte
    "Clear $clear, midpoint $mid, matte $matte"
    if ($clear -lt 0.65 -or $mid -gt 0.45 -or $matte -gt $mid + 0.04) { throw 'Unexpected blur response' }
    Set-Content -LiteralPath $settings -Value '20 1'
    Start-SaberTest $exe
    Set-SaberBounds 1180 790
    Save-FrostFrame home
    Send-SaberKey 83
    Save-FrostFrame settings
    Send-SaberKey 27
    Start-Sleep -Milliseconds 400
    Send-SaberKey 112
    Save-FrostFrame keys
    "Glass regression passed. Captures in $run"
} finally {
    $env:LOCALAPPDATA = $previous
    $env:SABER_FROST_TEST = $testBefore
    if ($app -and !$app.HasExited) { Stop-SaberTest }
}
