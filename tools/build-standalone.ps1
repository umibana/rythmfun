param([string]$NativeExecutable=(Join-Path $PSScriptRoot '..\target\release\rythmfunlauncher.exe'))
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$native=(Resolve-Path -LiteralPath $NativeExecutable).Path
$loader=Join-Path (Split-Path -Parent $native) 'WebView2Loader.dll'
if(-not(Test-Path -LiteralPath $loader)){throw 'WebView2Loader.dll missing from native build folder'}
$output=Join-Path $root 'target\standalone'
New-Item -ItemType Directory -Path $output -Force | Out-Null
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$source=Join-Path $PSScriptRoot 'standalone\Launcher.cs'
& $compiler /nologo /platform:x64 /r:System.Windows.Forms.dll /main:BootstrapTests "/out:$output\BootstrapTests.exe" $source (Join-Path $PSScriptRoot 'standalone\BootstrapTests.cs')
if($LASTEXITCODE){throw 'Standalone test compilation failed'}
& "$output\BootstrapTests.exe"
if($LASTEXITCODE){throw 'Standalone tests failed'}
& $compiler /nologo /target:winexe /platform:x64 /optimize+ /r:System.Windows.Forms.dll "/win32manifest:$root\src-tauri\windows.manifest" "/win32icon:$root\src-tauri\icons\icon.ico" "/resource:$native,application.exe" "/resource:$loader,WebView2Loader.dll" "/out:$output\rythmfunlauncher.exe" $source
if($LASTEXITCODE){throw 'Standalone compilation failed'}
& (Join-Path $PSScriptRoot 'test-launcher-manifests.ps1') -Executables @($native, (Join-Path $output 'rythmfunlauncher.exe'))
Write-Output "BUILT standalone: $output\rythmfunlauncher.exe"
