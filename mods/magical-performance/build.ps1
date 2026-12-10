param([string]$GamePackage='C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package')
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $GamePackage).Path
$managed=Join-Path $package 'Sinmai_Data\Managed'
$melon=Join-Path $package 'MelonLoader\net35'
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$output=Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Path $output -Force | Out-Null
& $compiler /nologo "/out:$output\PolicyTests.exe" "$PSScriptRoot\src\EffectPolicy.cs" "$PSScriptRoot\tests\PolicyTests.cs"
if($LASTEXITCODE -ne 0){throw 'Policy test compilation failed'}
& "$output\PolicyTests.exe"
if($LASTEXITCODE -ne 0){throw 'Policy tests failed'}
$references=@(
    "/reference:$melon\MelonLoader.dll",
    "/reference:$melon\0Harmony.dll",
    "/reference:$managed\Assembly-CSharp.dll",
    "/reference:$managed\UnityEngine.CoreModule.dll",
    "/reference:$managed\UnityEngine.ParticleSystemModule.dll",
    "/reference:$managed\UnityEngine.InputModule.dll",
    "/reference:$managed\UnityEngine.IMGUIModule.dll",
    "/reference:$managed\UnityEngine.TextRenderingModule.dll"
)
$sources=Get-ChildItem -LiteralPath "$PSScriptRoot\src" -Filter '*.cs' | ForEach-Object FullName
& $compiler /nologo /target:library "/out:$output\RythmFun.MagicalPerformance.dll" @references @sources
if($LASTEXITCODE -ne 0){throw 'Mod compilation failed'}
Copy-Item -LiteralPath "$melon\Mono.Cecil.dll" -Destination $output -Force
& $compiler /nologo "/out:$output\GameApiTests.exe" "/reference:$output\Mono.Cecil.dll" "$PSScriptRoot\tests\GameApiTests.cs"
if($LASTEXITCODE -ne 0){throw 'Game API test compilation failed'}
& "$output\GameApiTests.exe" "$managed\Assembly-CSharp.dll" "$output\RythmFun.MagicalPerformance.dll"
if($LASTEXITCODE -ne 0){throw 'Game API checks failed'}
Write-Output "Build verified: $output\RythmFun.MagicalPerformance.dll"
