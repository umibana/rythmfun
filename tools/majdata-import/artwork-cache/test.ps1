$ErrorActionPreference = 'Stop'
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
& (Join-Path $dir 'build.ps1')
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$testExe = Join-Path $dir 'ArtworkTests.exe'
$testSource = Join-Path $dir 'ArtworkTests.cs'
& $csc /nologo /target:exe "/out:$testExe" /r:System.Drawing.dll $testSource
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& $testExe (Join-Path $dir 'PrepareArtwork.exe')
$testResult = $LASTEXITCODE
Remove-Item -LiteralPath $testExe -Force -ErrorAction SilentlyContinue
exit $testResult
