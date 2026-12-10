param([string]$GamePackage='C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package')
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $GamePackage).Path
if(Get-Process -Name Sinmai -ErrorAction SilentlyContinue){throw 'Cierra maimai antes de instalar el mod.'}
$assembly=Join-Path $package 'Sinmai_Data\Managed\Assembly-CSharp.dll'
$gameHash=(Get-FileHash -LiteralPath $assembly -Algorithm SHA256).Hash
& "$PSScriptRoot\build.ps1" -GamePackage $package
if($LASTEXITCODE -ne 0){throw 'Build failed; installation stopped'}
if(Get-Process -Name Sinmai -ErrorAction SilentlyContinue){throw 'El juego se abrió durante la compilación; cierra maimai y repite.'}
if((Get-FileHash -LiteralPath $assembly -Algorithm SHA256).Hash -ne $gameHash){throw 'El juego cambió durante la compilación; repite la instalación.'}
$dll=Join-Path $PSScriptRoot 'build\RythmFun.MagicalPerformance.dll'
$mods=Join-Path $package 'Mods'
$userData=Join-Path $package 'UserData'
$target=Join-Path $mods 'RythmFun.MagicalPerformance.dll'
$config=Join-Path $userData 'RythmFun.MagicalPerformance.ini'
$backup=Join-Path $package ('Modding-backups\magical-performance-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
New-Item -ItemType Directory -Path $mods,$userData,$backup -Force | Out-Null
$hadDll=Test-Path -LiteralPath $target
$hadConfig=Test-Path -LiteralPath $config
if($hadDll){Copy-Item -LiteralPath $target -Destination $backup}
if($hadConfig){Copy-Item -LiteralPath $config -Destination $backup}
Copy-Item -LiteralPath $dll -Destination ($target+'.pending') -Force
Move-Item -LiteralPath ($target+'.pending') -Destination $target -Force
if(-not $hadConfig){Copy-Item -LiteralPath "$PSScriptRoot\default.ini" -Destination $config}
$sourceHash=(Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash
$installedHash=(Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
if($sourceHash -ne $installedHash){throw 'El hash del mod instalado no coincide con la compilación.'}
$record=[ordered]@{
    installedAt=(Get-Date).ToString('o');source=$PSScriptRoot;dll=$target;config=$config
    dllSha256=$installedHash;gameSha256=$gameHash;backup=$backup;replacedDll=$hadDll;preservedConfig=$hadConfig
}
$record | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $backup 'installation.json') -Encoding UTF8
$record | ConvertTo-Json
