param(
    [string]$SdezPackage='C:\Users\Lost\Documents\Games\MAIMAI CIRCLE+\Package',
    [string]$Majdata='C:\Users\Lost\Documents\Games\MajdataPlay',
    [string]$OriginalMajdataAssembly=''
)
$ErrorActionPreference='Stop'
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$output=Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Path $output -Force | Out-Null
$policy=Join-Path $PSScriptRoot 'src\ShortcutPolicy.cs'
& $compiler /nologo "/out:$output\SdezQuitTests.exe" $policy (Join-Path $PSScriptRoot 'tests\SdezQuitTests.cs')
if($LASTEXITCODE -ne 0){throw 'SDEZ quit tests compilation failed'}
& "$output\SdezQuitTests.exe"
if($LASTEXITCODE -ne 0){throw 'SDEZ quit tests failed'}
$runtime=Join-Path $PSScriptRoot 'src\Runtime.cs'
$windowClose=Join-Path $PSScriptRoot 'src\WindowClose.cs'
$reservation=Join-Path $PSScriptRoot 'src\SdezInputReservation.cs'
& $compiler /nologo "/out:$output\PolicyTests.exe" $policy $reservation (Join-Path $PSScriptRoot 'tests\PolicyTests.cs')
if($LASTEXITCODE -ne 0){throw 'Policy tests compilation failed'}
& "$output\PolicyTests.exe"
if($LASTEXITCODE -ne 0){throw 'Policy tests failed'}
& $compiler /nologo /target:library "/out:$output\RythmFun.NdxShortcuts.Sdez.dll" "/reference:$SdezPackage\MelonLoader\net35\MelonLoader.dll" "/reference:$SdezPackage\MelonLoader\net35\0Harmony.dll" $policy $runtime $windowClose $reservation (Join-Path $PSScriptRoot 'src\SdezShortcuts.cs')
if($LASTEXITCODE -ne 0){throw 'SDEZ mod compilation failed'}
$managed=Join-Path $Majdata 'MajdataPlay_Data\Managed'
& $compiler /noconfig /nologo /target:library /define:MAJDATA /nostdlib+ "/reference:$managed\mscorlib.dll" "/reference:$managed\System.dll" "/reference:$managed\System.Core.dll" "/out:$output\RythmFun.NdxShortcuts.Majdata.dll" $policy $runtime $windowClose (Join-Path $PSScriptRoot 'src\MajdataShortcuts.cs') (Join-Path $PSScriptRoot 'src\MajdataAssemblyInfo.cs')
if($LASTEXITCODE -ne 0){throw 'Majdata mod compilation failed'}
& $compiler /nologo "/out:$output\MajdataAdapterTests.exe" "/reference:$output\RythmFun.NdxShortcuts.Majdata.dll" (Join-Path $PSScriptRoot 'tests\MajdataAdapterTests.cs')
if($LASTEXITCODE -ne 0){throw 'Majdata integration test compilation failed'}
& "$output\MajdataAdapterTests.exe"
if($LASTEXITCODE -ne 0){throw 'Majdata integration tests failed'}
$cecil=Join-Path $SdezPackage 'MelonLoader\net35\Mono.Cecil.dll'
Copy-Item -LiteralPath $cecil -Destination $output -Force
& $compiler /nologo "/out:$output\SdezApiTests.exe" "/reference:$cecil" (Join-Path $PSScriptRoot 'tests\SdezApiTests.cs')
if($LASTEXITCODE -ne 0){throw 'SDEZ API test compilation failed'}
& "$output\SdezApiTests.exe" (Join-Path $SdezPackage 'Sinmai_Data\Managed\Assembly-CSharp.dll')
if($LASTEXITCODE -ne 0){throw 'SDEZ API tests failed'}
& $compiler /nologo "/out:$output\PatchMajdata.exe" "/reference:$cecil" (Join-Path $PSScriptRoot 'tools\PatchMajdata.cs')
if($LASTEXITCODE -ne 0){throw 'Majdata patcher compilation failed'}
$original=Join-Path $Majdata 'MajdataPlay_Data\Managed\Assembly-CSharp.dll'
if($env:RYTHMFUN_MAJDATA_ORIGINAL){$original=$env:RYTHMFUN_MAJDATA_ORIGINAL}
if($OriginalMajdataAssembly){$original=$OriginalMajdataAssembly}
& "$output\PatchMajdata.exe" $original "$output\RythmFun.NdxShortcuts.Majdata.dll" "$output\Assembly-CSharp.dll" $managed
if($LASTEXITCODE -ne 0){throw 'Majdata patch validation failed'}
Write-Output "Build ready in $output. Close both games before installing."

