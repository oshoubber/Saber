#Requires -Version 7.0
[CmdletBinding()]
param([string]$OutputFile='dist\Saber.exe',[switch]$QA,[switch]$PrepareEngines,[switch]$Offline)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try{
    function Test-SaberHash([string]$file,[string]$expected){
        if(!(Test-Path -LiteralPath $file -PathType Leaf)){return $false}
        if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected){throw "Unexpected SHA-256 for $file"}
        return $true
    }
    function Get-SaberArchive([string]$url,[string]$hash,[string]$file){
        if(!(Test-Path -LiteralPath $file)){
            if($Offline){throw "Offline build requires cached $file"}
            Invoke-WebRequest -Uri $url -OutFile $file
        }
        if(!(Test-SaberHash $file $hash)){throw "Missing $file"}
    }
    $ffhash='ED8F66CB877087A96F5BBB40A2944F0E764F2AD8870D5CB647360D912E62BC07'
    $mpvhash='0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A'
    if(!$PrepareEngines){
        $options=@()
        if($QA){$options+='--features','qa'}
        if($Offline){$options+='--offline'}
        cargo build --release --locked @options
        if($LASTEXITCODE){throw 'Build failed'}
    }
    New-Item -Type Directory -Path target\runtimes -Force | Out-Null
    $seven=Get-Command 7z.exe -ErrorAction SilentlyContinue
    $tool=if($seven){$seven.Source}else{'C:\Program Files\PeaZip\res\bin\7z\7z.exe'}
    if(!(Test-Path $tool)){throw 'Install 7-Zip or put 7z.exe on PATH'}
    if(!(Test-SaberHash 'target\runtimes\libmpv-2.dll' $mpvhash)){
        Get-SaberArchive 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z' '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5' 'target\runtimes\mpv.7z'
        & $tool e target\runtimes\mpv.7z libmpv-2.dll -otarget\runtimes -y
        if($LASTEXITCODE -or !(Test-SaberHash 'target\runtimes\libmpv-2.dll' $mpvhash)){throw 'libmpv extraction failed'}
    }
    # Older checkouts used the full build. Replace only that known build.
    $ff='target\runtimes\ffmpeg.exe'
    $old='3AB4A9C404504EBFF6662D6A48661DB952F88EE7FB7D5949A711CAD7A763B2CF'
    if(!(Test-Path -LiteralPath $ff) -or !(Test-Path 'target\runtimes\LICENSE') -or
        !(Test-Path 'target\runtimes\README.txt') -or (Get-FileHash $ff).Hash -eq $old){
        Get-SaberArchive 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.7z' '835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c' 'target\runtimes\essentials.7z'
        & $tool e target\runtimes\essentials.7z -r ffmpeg.exe LICENSE README.txt -otarget\runtimes -y
        if($LASTEXITCODE){throw 'FFmpeg extraction failed'}
    }
    if(!(Test-SaberHash $ff $ffhash)){throw 'FFmpeg missing'}
    if($PrepareEngines){return}
    .\notices.ps1

    # One solid stream lets the second engine reuse matching FFmpeg code.
    # Keep the order in sync with ENGINES in src/runtime.rs.
    $key="bcj-128-v1-$($ffhash.Substring(0,16))-$($mpvhash.Substring(0,16))"
    $xz="$PSScriptRoot\target\runtimes\$key.xz"
    $stamp="$xz.sha256"
    if(!(Test-Path $xz) -or !(Test-Path $stamp) -or (Get-FileHash $xz).Hash -ne (Get-Content $stamp -Raw).Trim()){
        $raw=Join-Path "$PSScriptRoot\target" ("engines-"+[guid]::NewGuid())
        try{
            $output=[IO.File]::Open($raw,[IO.FileMode]::CreateNew)
            try{
                foreach($path in $ff,'target\runtimes\libmpv-2.dll'){
                    $source=[IO.File]::OpenRead("$PSScriptRoot\$path")
                    try{$source.CopyTo($output)}finally{$source.Dispose()}
                }
            }finally{$output.Dispose()}
            & $tool a -txz -mx=9 -mf=BCJ -md=128m -mmt=2 -mfb=273 "$raw.xz" $raw
            if($LASTEXITCODE){throw 'Engine compression failed'}
            Move-Item -LiteralPath "$raw.xz" -Destination $xz -Force
            (Get-FileHash $xz).Hash | Set-Content $stamp -Encoding ascii
        }finally{
            Remove-Item -LiteralPath $raw,"$raw.xz" -ErrorAction SilentlyContinue
        }
    }
    $temp=Join-Path "$PSScriptRoot\target" ("portable-"+[guid]::NewGuid()+".exe")
    Copy-Item -LiteralPath target\release\Saber.exe -Destination $temp
    $stream=[IO.File]::Open($temp,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite)
    try{
        [void]$stream.Seek(0,[IO.SeekOrigin]::End)
        $zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
        try{
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$xz,'engines.xz',[IO.Compression.CompressionLevel]::NoCompression)
            foreach($path in 'target\runtimes\LICENSE','target\runtimes\README.txt','assets\SOURCE.txt','assets\notices.txt','assets\mpv-gpl.txt','assets\mpv-copyright.txt'){
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,"$PSScriptRoot\$path",[IO.Path]::GetFileName($path),[IO.Compression.CompressionLevel]::SmallestSize)
            }
        }finally{$zip.Dispose()}
    }finally{$stream.Dispose()}
    $file=[IO.Path]::GetFullPath($OutputFile,$PSScriptRoot)
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
    Move-Item -LiteralPath $temp -Destination $file -Force
    Get-FileHash -LiteralPath $file
}finally{Pop-Location}
