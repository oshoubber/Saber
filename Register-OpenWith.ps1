# Add a per-user handler without changing any extension default or UserChoice.
[CmdletBinding()]
param([string]$Executable=(Join-Path $PSScriptRoot 'Snipma.exe'))
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Executable).Path
if([IO.Path]::GetFileName($exe) -ine 'Snipma.exe'){throw 'Point to Snipma.exe'}
if(!(Test-Path (Join-Path (Split-Path $exe) 'libmpv-2.dll'))){throw 'Missing libmpv-2.dll'}
$types='.mp4','.m4v','.mov','.mkv','.webm','.avi','.wmv','.flv','.mpg','.mpeg','.ts','.m2ts','.mts','.3gp','.ogv','.vob','.mxf'
$classes=[Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\Classes')
$command='"'+$exe+'" "%1"'
function Set-SnipmaValue([string]$path,[string]$name,[string]$value){
    $key=$classes.CreateSubKey($path)
    try{$key.SetValue($name,$value,[Microsoft.Win32.RegistryValueKind]::String)}finally{$key.Dispose()}
}
try{
    $app='Applications\Snipma.exe'
    $handler='Snipma.Video'
    Set-SnipmaValue $app 'FriendlyAppName' 'Snipma'
    Set-SnipmaValue $handler '' 'Snipma video'
    Set-SnipmaValue "$handler\Application" 'ApplicationName' 'Snipma'
    foreach($key in @($app,$handler)){
        Set-SnipmaValue "$key\DefaultIcon" '' ('"'+$exe+'",0')
        Set-SnipmaValue "$key\shell\open\command" '' $command
    }
    foreach($ext in $types){
        Set-SnipmaValue "$app\SupportedTypes" $ext ''
        Set-SnipmaValue "$ext\OpenWithProgids" $handler ''
    }
    $check=$classes.OpenSubKey("$handler\shell\open\command")
    try{if($check.GetValue('') -ne $command){throw 'Command mismatch'}}finally{$check.Dispose()}
    foreach($ext in $types){
        $check=$classes.OpenSubKey("$ext\OpenWithProgids")
        try{if($handler -notin $check.GetValueNames()){throw "Handler missing for $ext"}}finally{$check.Dispose()}
    }
}finally{$classes.Dispose()}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SnipmaRefresh {
 [DllImport("shell32.dll")] public static extern void SHChangeNotify(uint e, uint flags, IntPtr a, IntPtr b);
}
'@
[SnipmaRefresh]::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)
"Verified $($types.Count) Open with types for $command"
