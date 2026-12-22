#Requires -Version 7.0
[CmdletBinding()]
param([string]$OutputFile='dist\Saber.exe',[switch]$QA)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try{
    function Test-SaberHash([string]$file,[string]$expected){
        if(!(Test-Path -LiteralPath $file -PathType Leaf)){return $false}
        if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected){throw "Unexpected SHA-256 for $file"}
        return $true
    }
    function Get-SaberArchive([string]$url,[string]$hash,[string]$file){
        if(!(Test-Path -LiteralPath $file)){Invoke-WebRequest -Uri $url -OutFile $file}
        if(!(Test-SaberHash $file $hash)){throw "Missing $file"}
    }
    $ffhash='3AB4A9C404504EBFF6662D6A48661DB952F88EE7FB7D5949A711CAD7A763B2CF'
    $mpvhash='0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A'
    $options=if($QA){@('--features','qa')}else{@()}
    cargo build --release --locked @options
    if($LASTEXITCODE){throw 'Build failed'}
    New-Item -Type Directory -Path target\runtimes -Force | Out-Null
    if(!(Test-SaberHash 'target\runtimes\libmpv-2.dll' $mpvhash)){
        $seven=Get-Command 7z.exe -ErrorAction SilentlyContinue
        $tool=if($seven){$seven.Source}else{'C:\Program Files\PeaZip\res\bin\7z\7z.exe'}
        if(!(Test-Path $tool)){throw 'Install 7-Zip or put 7z.exe on PATH'}
        Get-SaberArchive 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z' '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5' 'target\runtimes\mpv.7z'
        & $tool e target\runtimes\mpv.7z libmpv-2.dll -otarget\runtimes -y
        if($LASTEXITCODE -or !(Test-SaberHash 'target\runtimes\libmpv-2.dll' $mpvhash)){throw 'libmpv extraction failed'}
    }
    if(!(Test-SaberHash 'target\runtimes\ffmpeg.exe' $ffhash)){
        Get-SaberArchive 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-full_build.zip' 'f9a83be8f97b8989a223a15e4af234accd0842bacf7c126af5a3aae759785e48' 'target\runtimes\ffmpeg.zip'
        $z=[IO.Compression.ZipFile]::OpenRead((Resolve-Path target\runtimes\ffmpeg.zip))
        try{
            foreach($name in 'ffmpeg.exe','LICENSE','README.txt'){
                $item=$z.Entries | Where-Object Name -eq $name | Select-Object -First 1
                [IO.Compression.ZipFileExtensions]::ExtractToFile($item,"$PSScriptRoot\target\runtimes\$name",$true)
            }
        }finally{$z.Dispose()}
        if(!(Test-SaberHash 'target\runtimes\ffmpeg.exe' $ffhash)){throw 'FFmpeg extraction failed'}
    }
    .\notices.ps1
    $temp=Join-Path "$PSScriptRoot\target" ("portable-"+[guid]::NewGuid()+".exe")
    Copy-Item -LiteralPath target\release\Saber.exe -Destination $temp
    $stream=[IO.File]::Open($temp,[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite)
    try{
        [void]$stream.Seek(0,[IO.SeekOrigin]::End)
        $zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
        try{
            foreach($path in 'target\runtimes\libmpv-2.dll','target\runtimes\ffmpeg.exe','target\runtimes\LICENSE','target\runtimes\README.txt','assets\SOURCE.txt','assets\notices.txt','assets\mpv-gpl.txt','assets\mpv-copyright.txt'){
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,"$PSScriptRoot\$path",[IO.Path]::GetFileName($path),[IO.Compression.CompressionLevel]::Fastest)
            }
        }finally{$zip.Dispose()}
    }finally{$stream.Dispose()}
    $file=[IO.Path]::GetFullPath($OutputFile,$PSScriptRoot)
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
    Move-Item -LiteralPath $temp -Destination $file -Force
    Get-FileHash -LiteralPath $file
}finally{Pop-Location}
