param([string]$GamePackage='C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package')
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $GamePackage).Path
$managed=Join-Path $package 'Sinmai_Data\Managed'
$melon=Join-Path $package 'MelonLoader\net35'
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$output=Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Path $output -Force | Out-Null
& $compiler /nologo "/out:$output\ConversionTests.exe" "$PSScriptRoot\src\StepConversion.cs" "$PSScriptRoot\tests\ConversionTests.cs"
if($LASTEXITCODE -ne 0){throw 'Conversion tests compilation failed'}
& "$output\ConversionTests.exe"
if($LASTEXITCODE -ne 0){throw 'Conversion tests failed'}
$refs=@("/reference:$melon\MelonLoader.dll","/reference:$melon\0Harmony.dll","/reference:$managed\Assembly-CSharp.dll","/reference:$managed\UnityEngine.dll","/reference:$managed\UnityEngine.CoreModule.dll","/reference:$managed\UnityEngine.UIModule.dll","/reference:$managed\UnityEngine.UI.dll","/reference:$managed\Unity.TextMeshPro.dll")
& $compiler /nologo /codepage:65001 /target:library "/out:$output\RythmFun.MagicalTimingSteps.dll" @refs "$PSScriptRoot\src\StepConversion.cs" "$PSScriptRoot\src\MagicalTimingSteps.cs"
if($LASTEXITCODE -ne 0){throw 'Timing Steps mod compilation failed'}
Copy-Item -LiteralPath "$melon\Mono.Cecil.dll" -Destination $output -Force
& $compiler /nologo "/out:$output\ApiTests.exe" "/reference:$output\Mono.Cecil.dll" "$PSScriptRoot\tests\ApiTests.cs"
if($LASTEXITCODE -ne 0){throw 'API tests compilation failed'}
& "$output\ApiTests.exe" "$managed\Assembly-CSharp.dll" "$output\RythmFun.MagicalTimingSteps.dll"
if($LASTEXITCODE -ne 0){throw 'API tests failed'}
Write-Output "Verified conversion build: $output"
