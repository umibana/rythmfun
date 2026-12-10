param(
    [Parameter(Mandatory)][string]$ZigPath,
    [string]$GameSource = 'C:\Users\Lost\Documents\Games\CHUNITHM Mate\chuniqol-git'
)
$ErrorActionPreference = 'Stop'
if ((& $ZigPath version).Trim() -ne '0.13.0') { throw 'Requires Zig 0.13.0' }
$build = Join-Path $PSScriptRoot 'build'
$mh = Join-Path $GameSource 'vendor/minhook'
New-Item -ItemType Directory -Force $build | Out-Null
$objects = @()
foreach ($source in @('buffer','hook','trampoline','hde/hde32')) {
    $object = Join-Path $build (($source -replace '/', '-') + '.o')
    & $ZigPath cc -target x86-windows-gnu -O2 -I (Join-Path $mh 'include') -c (Join-Path $mh "src/$source.c") -o $object
    if ($LASTEXITCODE) { throw "MinHook compile failed: $source" }
    $objects += $object
}
& $ZigPath c++ -target x86-windows-gnu -std=c++17 -O2 -Wall -Wextra -static -shared -I (Join-Path $mh 'include') (Join-Path $PSScriptRoot 'capture.cpp') @objects -lbcrypt -o (Join-Path $build 'chuni-retry-capture.dll')
if ($LASTEXITCODE) { throw 'Capture build failed' }
& $ZigPath c++ -target x86-windows-gnu -std=c++17 -O2 -static (Join-Path $PSScriptRoot 'smoke.cpp') -o (Join-Path $build 'capture-smoke.exe')
if ($LASTEXITCODE) { throw 'Smoke host build failed' }
$log = Join-Path $build ('smoke-' + [guid]::NewGuid().ToString('N') + '.tsv')
& (Join-Path $build 'capture-smoke.exe') (Join-Path $build 'chuni-retry-capture.dll') $log
if ($LASTEXITCODE) { throw 'Unsupported-host rejection test failed' }
$text = Get-Content -LiteralPath $log -Raw
if (!$text.Contains('# REFUSED executable SHA256 mismatch') -or $text.Contains('# READY')) { throw 'Incorrect refusal record' }
Write-Output 'PASS x86 DLL build and unsupported-host rejection. Gameplay capture pending next launch.'
