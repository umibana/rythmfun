param([string]$GamePackage='C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package')
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $GamePackage).Path
if((Split-Path (Split-Path $package) -Leaf) -notmatch 'MAGICAL'){throw 'Installer is restricted to MAGICAL'}
if(Get-Process Sinmai -ErrorAction SilentlyContinue){throw 'Close Sinmai before installing'}
& (Join-Path $PSScriptRoot 'build.ps1') -GamePackage $package
if(Get-Process Sinmai -ErrorAction SilentlyContinue){throw 'Sinmai started during build; installation deferred'}
$source=Join-Path $PSScriptRoot 'build\RythmFun.MagicalTimingSteps.dll'
$destination=Join-Path $package 'Mods\RythmFun.MagicalTimingSteps.dll'
$backup=Join-Path $package ('Modding-backups\timing-steps-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $backup -Force | Out-Null
$existed=Test-Path -LiteralPath $destination
if($existed){Copy-Item -LiteralPath $destination -Destination (Join-Path $backup 'RythmFun.MagicalTimingSteps.dll')}
try {
 Copy-Item -LiteralPath $source -Destination $destination -Force
 $expected=(Get-FileHash -LiteralPath $source).Hash
 $actual=(Get-FileHash -LiteralPath $destination).Hash
 if($actual -ne $expected){throw 'Installed hash mismatch'}
 @{path=$destination;hash=$actual;previousFile=$existed;installed=(Get-Date -Format o)} | ConvertTo-Json | Set-Content -Encoding utf8 (Join-Path $backup 'installation.json')
 Write-Output "Installed: $destination"
 Write-Output "Backup / record: $backup"
} catch {
 if($existed){Copy-Item -LiteralPath (Join-Path $backup 'RythmFun.MagicalTimingSteps.dll') -Destination $destination -Force}
 elseif(Test-Path -LiteralPath $destination){Remove-Item -LiteralPath $destination}
 throw
}
