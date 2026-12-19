#Requires -Version 7.0
[CmdletBinding()]
param([switch]$Zip)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try{
    function Test-SnipmaHash([string]$file,[string]$expected){
        if(!(Test-Path -LiteralPath $file -PathType Leaf)){return $false}
        if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected){throw "Unexpected SHA-256 for $file"}
        return $true
    }
    function Get-SnipmaArchive([string]$url,[string]$hash,[string]$file){
        if(!(Test-Path -LiteralPath $file)){Invoke-WebRequest -Uri $url -OutFile $file}
        if(!(Test-SnipmaHash $file $hash)){throw "Missing $file"}
    }
    $ffhash='3AB4A9C404504EBFF6662D6A48661DB952F88EE7FB7D5949A711CAD7A763B2CF'
    $mpvhash='0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A'
    cargo build --release --locked
    if($LASTEXITCODE){throw 'Build failed'}
    New-Item -Type Directory -Path dist\engines,target\runtimes -Force | Out-Null
    if(!(Test-SnipmaHash 'dist\libmpv-2.dll' $mpvhash)){
        $seven=Get-Command 7z.exe -ErrorAction SilentlyContinue
        $tool=if($seven){$seven.Source}else{'C:\Program Files\PeaZip\res\bin\7z\7z.exe'}
        if(!(Test-Path $tool)){throw 'Install 7-Zip or put 7z.exe on PATH'}
        Get-SnipmaArchive 'https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z' '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5' 'target\runtimes\mpv.7z'
        & $tool e target\runtimes\mpv.7z libmpv-2.dll -odist -y
        if($LASTEXITCODE -or !(Test-SnipmaHash 'dist\libmpv-2.dll' $mpvhash)){throw 'libmpv extraction failed'}
    }
    if(!(Test-SnipmaHash 'dist\engines\ffmpeg.exe' $ffhash)){
        Get-SnipmaArchive 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-full_build.zip' 'f9a83be8f97b8989a223a15e4af234accd0842bacf7c126af5a3aae759785e48' 'target\runtimes\ffmpeg.zip'
        $z=[IO.Compression.ZipFile]::OpenRead((Resolve-Path target\runtimes\ffmpeg.zip))
        try{
            foreach($name in 'ffmpeg.exe','LICENSE','README.txt'){
                $item=$z.Entries | Where-Object Name -eq $name | Select-Object -First 1
                [IO.Compression.ZipFileExtensions]::ExtractToFile($item,"$PSScriptRoot\dist\engines\$name",$true)
            }
        }finally{$z.Dispose()}
        if(!(Test-SnipmaHash 'dist\engines\ffmpeg.exe' $ffhash)){throw 'FFmpeg extraction failed'}
    }
    .\notices.ps1
    Copy-Item -LiteralPath target\release\Snipma.exe,assets\notices.txt,assets\mpv-gpl.txt,assets\mpv-copyright.txt,Register-OpenWith.ps1,README.md -Destination dist
    Copy-Item -LiteralPath assets\SOURCE.txt -Destination dist\engines
    $names=@('Snipma.exe','libmpv-2.dll','README.md','Register-OpenWith.ps1','notices.txt','mpv-copyright.txt','mpv-gpl.txt','engines\ffmpeg.exe','engines\LICENSE','engines\README.txt','engines\SOURCE.txt')
    $names | ForEach-Object {"$((Get-FileHash -LiteralPath "dist\$_").Hash)  $_"} | Set-Content dist\SHA256SUMS.txt -Encoding ascii
    if($Zip){
        $file="$PSScriptRoot\Snipma-Windows-x64.zip"
        $tmp=Join-Path "$PSScriptRoot\target" ("portable-"+[guid]::NewGuid()+".zip")
        $z=[IO.Compression.ZipFile]::Open($tmp,[IO.Compression.ZipArchiveMode]::Create)
        try{foreach($name in ($names+'SHA256SUMS.txt')){
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z,"$PSScriptRoot\dist\$name",('Snipma/'+$name.Replace('\','/')),[IO.Compression.CompressionLevel]::Fastest)
        }}finally{$z.Dispose()}
        Move-Item -LiteralPath $tmp -Destination $file -Force
        Get-FileHash $file
    }
}finally{Pop-Location}
