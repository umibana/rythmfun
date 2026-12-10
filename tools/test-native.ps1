param([switch]$Offline, [string]$Filter='')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$arguments = @('test', '--manifest-path', (Join-Path $root 'src-tauri\Cargo.toml'), '--lib', '--no-run', '--message-format=json')
if ($Offline) { $arguments += '--offline' }
$output = & cargo @arguments
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$artifacts = @($output | ForEach-Object {
    try { $record = $_ | ConvertFrom-Json } catch { return }
    if ($record.reason -eq 'compiler-artifact' -and $record.profile.test -and $record.executable) {
        $record.executable
    }
})
if ($artifacts.Count -ne 1) { throw "Expected one native test harness; found $($artifacts.Count)." }
$original = [IO.Path]::GetFullPath($artifacts[0])
if ($env:OS -ne 'Windows_NT') {
    if($Filter){ & $original $Filter } else { & $original }
    exit $LASTEXITCODE
}

# Tauri embeds its Common Controls manifest in binaries, not library test
# harnesses. Use a fresh path so Windows does not reuse an activation-context
# cache from an earlier run without a manifest. Child-process tests use it too.
$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('rythmfun-native-tests-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $testRoot | Out-Null
$executable = Join-Path $testRoot 'native-tests.exe'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'test-native.manifest') -Destination ($executable + '.manifest')
Copy-Item -LiteralPath $original -Destination $executable
$loader = Join-Path (Split-Path -Parent (Split-Path -Parent $original)) 'WebView2Loader.dll'
if (Test-Path -LiteralPath $loader) { Copy-Item -LiteralPath $loader -Destination $testRoot }
if($Filter){ & $executable --test-threads=1 $Filter } else { & $executable --test-threads=1 }
$result = $LASTEXITCODE
Write-Host "Native test artifacts: $testRoot"
exit $result
