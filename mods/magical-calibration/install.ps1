param([string]$GamePackage='C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package')
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $GamePackage).Path
if((Split-Path (Split-Path $package) -Leaf) -notmatch 'MAGICAL'){throw 'This installer is only for MAGICAL'}
if(Get-Process Sinmai -ErrorAction SilentlyContinue){throw 'Close Sinmai before installing'}
& (Join-Path $PSScriptRoot 'build.ps1') -GamePackage $package
if(Get-Process Sinmai -ErrorAction SilentlyContinue){throw 'Sinmai started during build; close it before installing'}
$backup=Join-Path $package ('Modding-backups\magical-calibration-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $backup -Force | Out-Null
$files=@(
 @{name='RythmFun.MagicalCalibration.dll';source=(Join-Path $PSScriptRoot 'build\RythmFun.MagicalCalibration.dll');destination=(Join-Path $package 'Mods\RythmFun.MagicalCalibration.dll')},
 @{name='beat.acb';source=(Join-Path $PSScriptRoot 'build\beat.acb');destination=(Join-Path $package 'UserData\RythmFun.MagicalCalibration\beat.acb')},
 @{name='beat.awb';source=(Join-Path $PSScriptRoot 'build\beat.awb');destination=(Join-Path $package 'UserData\RythmFun.MagicalCalibration\beat.awb')}
)
foreach($file in $files){
 $file.existed=Test-Path -LiteralPath $file.destination
 if($file.existed){Copy-Item -LiteralPath $file.destination -Destination (Join-Path $backup $file.name)}
}
$written=@()
try {
 foreach($file in $files){
  New-Item -ItemType Directory -Path (Split-Path $file.destination) -Force | Out-Null
  $written+=$file
  Copy-Item -LiteralPath $file.source -Destination $file.destination -Force
  $expected=(Get-FileHash -LiteralPath $file.source).Hash
  $actual=(Get-FileHash -LiteralPath $file.destination).Hash
  if($expected -ne $actual){throw "Installed hash mismatch: $($file.name)"}
  $file.hash=$actual
 }
 $files | Select-Object name,destination,existed,hash | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $backup 'installation.json')
 Write-Output "Installed only in $package"
 Write-Output "Installation record / backup: $backup"
} catch {
 foreach($file in $written){
  if($file.existed){Copy-Item -LiteralPath (Join-Path $backup $file.name) -Destination $file.destination -Force}
  elseif(Test-Path -LiteralPath $file.destination){Remove-Item -LiteralPath $file.destination}
 }
 throw
}
