param([string]$GamePackage='C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package')
$ErrorActionPreference='Stop'
$package=(Resolve-Path -LiteralPath $GamePackage).Path
$managed=Join-Path $package 'Sinmai_Data\Managed'
$melon=Join-Path $package 'MelonLoader\net35'
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$output=Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Path $output -Force | Out-Null
& $compiler /nologo "/out:$output\PolicyTests.exe" "$PSScriptRoot\src\CalibrationSession.cs" "$PSScriptRoot\tests\PolicyTests.cs"
if($LASTEXITCODE -ne 0){throw 'Policy compilation failed'}
& "$output\PolicyTests.exe"
if($LASTEXITCODE -ne 0){throw 'Policy tests failed'}
& $compiler /nologo "/out:$output\AccessTests.exe" "$PSScriptRoot\src\SelectionAccess.cs" "$PSScriptRoot\tests\AccessTests.cs"
if($LASTEXITCODE -ne 0){throw 'Selection access compilation failed'}
& "$output\AccessTests.exe"
if($LASTEXITCODE -ne 0){throw 'Selection access tests failed'}
& $compiler /nologo "/out:$output\PanelControlTests.exe" "$PSScriptRoot\src\PanelControls.cs" "$PSScriptRoot\tests\PanelControlTests.cs"
if($LASTEXITCODE -ne 0){throw 'Panel controls compilation failed'}
& "$output\PanelControlTests.exe"
if($LASTEXITCODE -ne 0){throw 'Panel controls tests failed'}
& $compiler /nologo "/out:$output\GenerateBeat.exe" "$PSScriptRoot\tools\GenerateBeat.cs"
if($LASTEXITCODE -ne 0){throw 'Audio generator compilation failed'}
& "$output\GenerateBeat.exe" "$output\beat.wav"
if($LASTEXITCODE -ne 0){throw 'Audio generation failed'}
$mcm=Join-Path (Split-Path $package) 'Modding-tools\MaiChartManager_26.3.0.0\MaiChartManager.CLI.exe'
& $mcm makeacb "$output\beat.wav" -O "$output\beat.acb"
if($LASTEXITCODE -ne 0){throw 'Native audio encoding failed'}
& $compiler /nologo "/out:$output\AudioTests.exe" "$PSScriptRoot\tests\AudioTests.cs"
if($LASTEXITCODE -ne 0){throw 'Audio test compilation failed'}
& "$output\AudioTests.exe" $output (Join-Path (Split-Path $mcm) 'ffmpeg.exe')
if($LASTEXITCODE -ne 0){throw 'Encoded audio tests failed'}
$hashes=@((Get-FileHash -LiteralPath "$managed\Assembly-CSharp.dll").Hash,(Get-FileHash -LiteralPath "$output\beat.acb").Hash,(Get-FileHash -LiteralPath "$output\beat.awb").Hash)
$contract='namespace RythmFun.MagicalCalibration { public static class GameContract { public const string GameHash="'+$hashes[0]+'"; public const string AcbHash="'+$hashes[1]+'"; public const string AwbHash="'+$hashes[2]+'"; } }'
[IO.File]::WriteAllText("$output\GameContract.cs",$contract)
$refs=@("/reference:$melon\MelonLoader.dll","/reference:$melon\0Harmony.dll","/reference:$managed\Assembly-CSharp.dll","/reference:$managed\Assembly-CSharp-firstpass.dll")
foreach($module in @('Core','Input','IMGUI','TextRendering','ImageConversion')){$refs+="/reference:$managed\UnityEngine.${module}Module.dll"}
& $compiler /nologo /codepage:65001 /target:library "/out:$output\RythmFun.MagicalCalibration.dll" @refs "$PSScriptRoot\src\CalibrationSession.cs" "$PSScriptRoot\src\MagicalCalibration.cs" "$PSScriptRoot\src\SelectionAccess.cs" "$PSScriptRoot\src\PanelControls.cs" "$output\GameContract.cs"
if($LASTEXITCODE -ne 0){throw 'Mod compilation failed'}
Copy-Item -LiteralPath "$melon\Mono.Cecil.dll" -Destination $output -Force
& $compiler /nologo "/out:$output\GameApiTests.exe" "/reference:$output\Mono.Cecil.dll" "$PSScriptRoot\tests\GameApiTests.cs"
if($LASTEXITCODE -ne 0){throw 'Native contract test compilation failed'}
& "$output\GameApiTests.exe" "$managed\Assembly-CSharp.dll" "$output\RythmFun.MagicalCalibration.dll"
if($LASTEXITCODE -ne 0){throw 'Native timing contract tests failed'}
Write-Output "Verified build: $output"
