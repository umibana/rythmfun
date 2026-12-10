param(
 [Parameter(Mandatory)][string]$ZigPath,
 [string]$GameSource='C:\Users\Lost\Documents\Games\CHUNITHM Mate\chuniqol-git'
)
$ErrorActionPreference='Stop'
if((& $ZigPath version).Trim() -ne '0.13.0'){throw 'Requires Zig 0.13.0'}
$build=Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Force $build | Out-Null
$mh=Join-Path $GameSource 'vendor/minhook'
$common=@('-target','x86-windows-gnu','-std=c++17','-O2','-Wall','-Wextra','-static')
& $ZigPath c++ @common (Join-Path $PSScriptRoot 'policy-tests.cpp') -o (Join-Path $build 'policy-tests.exe')
if($LASTEXITCODE){throw 'Policy test compilation failed'}
& (Join-Path $build 'policy-tests.exe')
if($LASTEXITCODE){throw 'Credit policy tests failed'}
$objects=@()
foreach($source in @('buffer','hook','trampoline','hde/hde32')){
 $object=Join-Path $build (($source -replace '/','-')+'.o')
 & $ZigPath cc -target x86-windows-gnu -O2 -I (Join-Path $mh 'include') -c (Join-Path $mh "src/$source.c") -o $object
 if($LASTEXITCODE){throw "MinHook compilation failed: $source"}
 $objects+=$object
}
& $ZigPath c++ @common -I (Join-Path $mh 'include') (Join-Path $PSScriptRoot 'adapter-tests.cpp') @objects -lbcrypt -o (Join-Path $build 'adapter-tests.exe')
if($LASTEXITCODE){throw 'Native adapter compilation failed'}
& (Join-Path $build 'adapter-tests.exe')
if($LASTEXITCODE){throw 'Native adapter tests failed'}
& $ZigPath c++ @common -I (Join-Path $mh 'include') -shared (Join-Path $PSScriptRoot 'practice.cpp') @objects -lbcrypt -o (Join-Path $build 'chuni-escape.dll')
if($LASTEXITCODE){throw 'Practice DLL compilation failed'}
& $ZigPath c++ @common (Join-Path $PSScriptRoot 'smoke.cpp') -o (Join-Path $build 'smoke.exe')
if($LASTEXITCODE){throw 'Smoke host compilation failed'}
[IO.File]::WriteAllText((Join-Path $build 'chuni-escape.ini'),"[escape]`r`nenabled=1`r`n")
& (Join-Path $build 'smoke.exe') (Join-Path $build 'chuni-escape.dll')
if($LASTEXITCODE){throw 'Unsupported host smoke test failed'}
if(!(Get-Content -LiteralPath (Join-Path $build 'chuni-escape.log') -Raw).Contains('REFUSED EXE hash')){throw 'Hash refusal not logged'}
Write-Output 'PASS practice build, credit scenarios, x86 native adapters and unsupported-host rejection'
