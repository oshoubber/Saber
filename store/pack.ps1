#Requires -Version 7.4
# Build and verify an unsigned x64 package. This script never signs or publishes.
[CmdletBinding(DefaultParameterSetName='Store')]
param(
    [Parameter(Mandatory,ParameterSetName='Test')][switch]$LocalTest,
    [Parameter(Mandatory,ParameterSetName='Store')][ValidatePattern('^[A-Za-z0-9.-]{3,50}$')][string]$Identity,
    [switch]$Offline
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$Title='Saber - Video Trimmer'
if ($LocalTest) { $Identity='LocalTest.Saber' }
$root=(Get-Item -LiteralPath "$PSScriptRoot/..").FullName
$OutputDirectory=Join-Path $root 'dist/store'
if ($LocalTest) { $OutputDirectory=Join-Path $OutputDirectory 'local-test' }
Push-Location $root
$originalFlags=$env:CARGO_ENCODED_RUSTFLAGS
try {
    if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-msvc') { throw 'Use the Windows x64 MSVC toolchain.' }
    if (!$Offline) { cargo fetch --locked --target x86_64-pc-windows-msvc }
    cargo fmt --all -- --check
    $edition=@('--release','--locked','--offline','--no-default-features','--target-dir','target/store')
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = @('-C','target-feature=+crt-static',
        "--remap-path-prefix=$HOME=/home","--remap-path-prefix=$cargoHome=/cargo",
        "--remap-path-prefix=$root=/saber") -join [char]31
    cargo clippy @edition --all-targets -- -D warnings
    cargo test @edition
    if ($Offline) {
        foreach ($file in 'libmpv-2.dll','ffmpeg.exe','LICENSE','README.txt') {
            if (!(Test-Path -LiteralPath "target/runtimes/$file")) { throw "Cache $file with ./package.ps1 -PrepareEngines first." }
        }
    }
    ./package.ps1 -PrepareEngines -Offline:$Offline
    ./notices.ps1 -Store
    $build = cargo build @edition --message-format=json-render-diagnostics |
        ConvertFrom-Json | Where-Object { $_.package_id -like '*#saber@*' }
    $Binary=($build | Where-Object executable).executable
    $ArtDirectory=($build | Where-Object out_dir).out_dir
    if (!$Binary -or (Split-Path $Binary -Leaf) -cne 'Saber.exe' -or !$ArtDirectory) { throw 'Missing Saber build outputs.' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$originalFlags
    Pop-Location
}
$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory |
    Where-Object { $_.Name -match '^10\.0\.\d+\.\d+$' -and
        (Test-Path "$_\x64\MakeAppx.exe") -and (Test-Path "$_\x64\MakePri.exe") } |
    Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (!$sdk) { throw 'Install the Windows 10 or 11 SDK with MakeAppx and MakePri.' }
function Invoke-SaberSdk([string]$Tool) {
    & "$sdk\x64\$Tool.exe" @args
    if ($LASTEXITCODE) { throw "$Tool exited with code $LASTEXITCODE" }
}

# Store reserves the last component and rejects a leading zero.
$v = [version](Get-Item -LiteralPath $Binary).VersionInfo.ProductVersion
$version = [version]::new(($v.Major+1),$v.Minor,$v.Build,0)
$manifest = (Get-Content "$PSScriptRoot/AppxManifest.xml" -Raw).Replace('@VERSION@', "$version")
$manifest = $manifest.Replace('@IDENTITY@', $Identity).Replace('@TITLE@', [Security.SecurityElement]::Escape($Title))
$work = Join-Path $PSScriptRoot "../target/msix/stage-$([guid]::NewGuid().ToString('N'))"
$stage = Join-Path $work 'package'
$assets = New-Item -ItemType Directory -Path "$stage/Assets" -Force
$out = New-Item -ItemType Directory -Path $OutputDirectory -Force
$filename = "Saber-$version-x64.msix"
if ($LocalTest) { $filename = "LOCAL-TEST-$filename" }
$package = Join-Path $work $filename
Set-Content "$stage/AppxManifest.xml" $manifest -Encoding utf8NoBOM -NoNewline
Copy-Item -LiteralPath $Binary -Destination "$stage/Saber.exe"
$media = New-Item -ItemType Directory -Path "$stage/media"
foreach ($file in 'libmpv-2.dll','ffmpeg.exe','LICENSE','README.txt') {
    Copy-Item -LiteralPath "$root/target/runtimes/$file" -Destination $media.FullName
}
foreach ($file in 'mpv-gpl.txt','mpv-copyright.txt','SOURCE.txt') {
    Copy-Item -LiteralPath "$root/assets/$file" -Destination $media.FullName
}
Copy-Item -LiteralPath "$root/target/store/notices.txt" -Destination $media.FullName
$icons = Get-ChildItem -LiteralPath $ArtDirectory -Filter '*.png' -File |
    Where-Object Name -Match '^(Square44x44Logo|Square150x150Logo|StoreLogo)\.(scale|targetsize)-'
if ($icons.Count -ne 24) { throw 'Incomplete MSIX icon set' }
$icons | Copy-Item -Destination $assets.FullName
Invoke-SaberSdk MakePri createconfig /cf "$work/pri.xml" /dq en-US /pv 10.0.0 /o
# Produce one self-contained package with all DPI variants.
[xml]$config = Get-Content "$work/pri.xml" -Raw
$config.SelectNodes('//packaging') | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$config.Save("$work/pri.xml")
Invoke-SaberSdk MakePri new /pr $stage /cf "$work/pri.xml" /mn "$stage/AppxManifest.xml" /of "$stage/resources.pri" /o
Invoke-SaberSdk MakeAppx pack /d $stage /p $package /o
Invoke-SaberSdk MakeAppx unpack /p $package /d "$work/check" /o
foreach ($file in Get-ChildItem -LiteralPath $stage -File -Recurse) {
    $relative = [IO.Path]::GetRelativePath($stage, $file.FullName)
    if ((Get-FileHash -LiteralPath $file.FullName).Hash -ne
        (Get-FileHash -LiteralPath "$work/check/$relative").Hash) { throw "Readback failed for $relative" }
}
[xml]$readback=Get-Content "$work/check/AppxManifest.xml" -Raw
if ($readback.Package.Identity.Name -cne $Identity -or
    $readback.Package.Properties.DisplayName -cne $Title -or
    $readback.Package.Identity.Version -cne "$version" -or
    $readback.Package.Applications.Application.Executable -cne 'Saber.exe') {
    throw 'Extracted manifest differs from the requested package.'
}
$bytes = [IO.File]::ReadAllBytes("$work/check/Saber.exe")
$image = [Text.Encoding]::ASCII.GetString($bytes)
foreach ($prefix in $root, $HOME, $cargoHome) {
    foreach ($path in $prefix, $prefix.Replace('\','/')) {
        if ($image.Contains($path,[StringComparison]::OrdinalIgnoreCase)) { throw 'Local build path in package.' }
    }
}
if (!$image.Contains('Microsoft Store edition') -or $image -match 'SABER_STORE_QA|winhttp\.dll|--install-update|--update-rollback|Check for updates daily|api\.github\.com') {
    throw 'Unexpected QA or portable build in Store binary'
}
$verify = Start-Process -FilePath "$work/check/Saber.exe" -ArgumentList '--verify-runtime' -WindowStyle Hidden -Wait -PassThru
if ($verify.ExitCode) { throw 'Unpacked Saber could not verify and load the packaged media engines.' }
Copy-Item -LiteralPath $package -Destination $out.FullName -Force
Copy-Item -LiteralPath "$assets/Square150x150Logo.scale-200.png" -Destination "$out/Saber-300.png" -Force
$hash = (Get-FileHash -LiteralPath "$out/$filename").Hash
"$hash  $filename" | Set-Content -LiteralPath "$out/$filename.sha256" -Encoding ascii
"Verified $out/$filename ($hash)"
"Extracted executable for testing: $work/check/Saber.exe"
