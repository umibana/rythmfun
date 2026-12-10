$ErrorActionPreference='Stop'
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$output=Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Path $output -Force | Out-Null
$policy=Join-Path $PSScriptRoot 'src\Policy.cs'
& $compiler /nologo "/out:$output\PolicyTests.exe" $policy (Join-Path $PSScriptRoot 'tests\PolicyTests.cs')
if($LASTEXITCODE){throw 'Policy test compilation failed'}
& "$output\PolicyTests.exe"
if($LASTEXITCODE){throw 'Policy tests failed'}
& $compiler /nologo /platform:x64 /main:EndpointTests "/out:$output\EndpointTests.exe" $policy "$PSScriptRoot\src\Bridge.cs" "$PSScriptRoot\tests\EndpointTests.cs"
if($LASTEXITCODE){throw 'Endpoint test compilation failed'}
& "$output\EndpointTests.exe"
if($LASTEXITCODE){throw 'Endpoint lifecycle tests failed'}
& $compiler /nologo /platform:x64 /main:SessionTests "/out:$output\SessionTests.exe" $policy "$PSScriptRoot\src\Bridge.cs" "$PSScriptRoot\tests\EndpointTests.cs" "$PSScriptRoot\tests\SessionTests.cs"
if($LASTEXITCODE){throw 'Session test compilation failed'}
& "$output\SessionTests.exe"
if($LASTEXITCODE){throw 'Session lifecycle tests failed'}
& $compiler /nologo /target:winexe /platform:x64 /optimize+ "/out:$output\RythmFun.HeadphoneVolume.exe" $policy (Join-Path $PSScriptRoot 'src\Bridge.cs')
if($LASTEXITCODE){throw 'Volume bridge compilation failed'}
Write-Output "Built and policy-tested: $output\RythmFun.HeadphoneVolume.exe"
