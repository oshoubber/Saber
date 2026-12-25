#Requires -Version 7.4
# Generate a local clip and capture the composited frames in the offscreen QA build.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Get-Item "$PSScriptRoot/..").FullName
$run = New-Item -ItemType Directory -Path "$root/target/store-shots/$([guid]::NewGuid().ToString('N'))"
$videos = New-Item -ItemType Directory -Path "$run/Videos"
$out = New-Item -ItemType Directory -Force -Path "$root/dist/store/screenshots"
$media = New-Item -ItemType Directory -Path "$run/media"
$ff = "$media/ffmpeg.exe"
$flags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $root
try {
    ./package.ps1 -PrepareEngines
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = @('-C','target-feature=+crt-static',"--remap-path-prefix=$HOME=/home","--remap-path-prefix=$cargoHome=/cargo","--remap-path-prefix=$root=/saber") -join [char]31
    $qa=@('--release','--locked','--offline','--no-default-features','--features','qa','--target-dir','target/store')
    cargo clippy @qa --all-targets -- -D warnings
    cargo build @qa
    Copy-Item -LiteralPath 'target/store/release/Saber.exe' -Destination "$run/SaberQA.exe"
    Copy-Item -LiteralPath 'target/runtimes/libmpv-2.dll','target/runtimes/ffmpeg.exe' -Destination $media.FullName
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags
    Pop-Location
}

# An original sunset panorama. Only the input movie uses this illustration.
Add-Type -AssemblyName System.Drawing
$canvas = [Drawing.Bitmap]::new(2560,1440)
$g = [Drawing.Graphics]::FromImage($canvas)
$g.SmoothingMode = 'AntiAlias'
$random = [Random]::new(41)
function New-SaberBrush($hex) {
    [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml("#$hex"))
}
function Set-SaberSky($top,$height,$start,$end) {
    $rect = [Drawing.Rectangle]::new(0,$top,2560,$height)
    $brush = [Drawing.Drawing2D.LinearGradientBrush]::new($rect,
        [Drawing.ColorTranslator]::FromHtml("#$start"),[Drawing.ColorTranslator]::FromHtml("#$end"),90.0)
    $g.FillRectangle($brush,$rect)
    $brush.Dispose()
}
try {
    Set-SaberSky 0 470 '28265D' 'EA7596'
    Set-SaberSky 470 430 'EA7596' 'FFDB8D'
    Set-SaberSky 900 540 'FDA583' '342D65'
    $sun = New-SaberBrush 'FFF2BE'
    $g.FillEllipse($sun,1490,334,320,320)
    for ($i=0;$i -lt 130;$i++) {
        $g.FillEllipse($sun,$random.Next(2560),$random.Next(330),2,2)
    }
    # Overlapping, irregular ridges around the lake.
    foreach ($layer in 0..3) {
        $brush = New-SaberBrush @('B65778','733D72','422D61','211F48')[$layer]
        $ridge = [Collections.Generic.List[Drawing.Point]]::new()
        $base = 900
        $ridge.Add([Drawing.Point]::new(0,$base))
        $noise=0
        for ($x=0;$x -le 2560;$x+=4) {
            $noise=$noise*0.94+$random.Next(-9,10)
            $y=630+87*$layer - [Math]::Abs($x-1560)*0.21 +
                80*[Math]::Cos($x/132.0+2*$layer) + 39*[Math]::Sin($x/58.0+$layer)+$noise
            $y=[Math]::Min($base,$y)
            $ridge.Add([Drawing.Point]::new($x,$y))
            if ($layer -ge 2 -and $y -lt $base-28) {
                $h=$random.Next(6,15+26*$layer)
                $ridge.Add([Drawing.Point]::new($x+1,$y-$h))
                $ridge.Add([Drawing.Point]::new($x+6,$y))
            }
        }
        $ridge.Add([Drawing.Point]::new(2560,$base))
        $g.FillPolygon($brush,$ridge.ToArray())
        $brush.Dispose()
    }
    $water = New-SaberBrush 'F99888'
    $g.FillRectangle($water,0,900,2560,4)
    for ($i=0;$i -lt 640;$i++) {
        $y=$random.Next(912,1440)
        $spread=50+($y-900)*0.6
        $x=1650+$random.Next(-$spread,$spread)
        $brush=if ($i%5 -eq 0) {$sun} else {$water}
        $g.FillEllipse($brush,$x,$y,$random.Next(6,100),$random.Next(1,5))
    }
    $pine=New-SaberBrush '121632'
    foreach ($side in 0,1) {
        for ($i=0;$i -lt 175;$i++) {
            $d=$random.Next(0,1020)
            $x=if ($side) {2560-$d*0.63} else {$d}
            $h=(1050-$d)*$random.Next(10,110)/100
            $g.FillRectangle($pine,$x-3,1440-$h,6,$h)
            for ($j=0;$j -lt 10;$j++) {
                $w=$h*(0.032+$j*0.014)
                $y=1440-$h+$j*$h*0.095
                $g.FillPolygon($pine,[Drawing.Point[]]@(
                    [Drawing.Point]::new($x,$y),[Drawing.Point]::new($x-$w,$y+$h*0.24),
                    [Drawing.Point]::new($x,$y+$h*0.20),[Drawing.Point]::new($x+$w,$y+$h*0.24)))
            }
        }
    }
    $canvas.Save("$run/sky.png",[Drawing.Imaging.ImageFormat]::Png)
} finally {
    $g.Dispose()
    $canvas.Dispose()
    foreach ($b in $sun,$water,$pine) { if ($b) { $b.Dispose() } }
}
$sample = "$videos/Alpine light.mp4"
& $ff -v error -i "$run/sky.png" -f lavfi -i 'anullsrc=r=48000:cl=stereo' -vf "zoompan=z='1.18+on/1800':x='(iw-iw/zoom)*on/287':y='(ih-ih/zoom)/2':d=288:s=1280x720:fps=24,format=yuv420p" -t 12 -c:v libx264 -preset veryfast -c:a aac $sample
$original = (Get-FileHash -LiteralPath $sample).Hash
$proc = Start-Process -FilePath "$run/SaberQA.exe" -WorkingDirectory $run.FullName -PassThru -WindowStyle Hidden -Environment @{
    SABER_STORE_QA=$run.FullName
    LOCALAPPDATA="$run/profile"
}
if (!$proc.WaitForExit(90000)) {
    $proc.Kill($true)
    $progress = Get-Content "$run/progress.txt" -ErrorAction SilentlyContinue
    throw "Offscreen capture timed out in $run. $progress"
}
if (Test-Path "$run/error.txt") { throw (Get-Content "$run/error.txt" -Raw) }
if ($proc.ExitCode -or !(Test-Path "$run/passed")) { throw "Capture or export failed in $run" }
if ((Get-FileHash -LiteralPath $sample).Hash -ne $original) { throw 'Source changed during export.' }
$clips = @(Get-ChildItem $videos.FullName -Filter '*.mp4' | Where-Object Name -ne 'Alpine light.mp4')
if ($clips.Count -ne 1) { throw 'Expected one exported clip.' }
& $ff -v error -xerror -i $clips[0].FullName -f null -
$frames = @(Get-ChildItem $run.FullName -Filter '*.ppm')
if ($frames.Count -ne 5) { throw 'Expected five screenshots.' }
foreach ($file in $frames) {
    & $ff -v error -y -i $file.FullName -frames:v 1 -update 1 "$out/$($file.BaseName).png"
}
"Verified export in $videos"
"Saved five screenshots in $out"
