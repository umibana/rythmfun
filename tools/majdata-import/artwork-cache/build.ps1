$ErrorActionPreference = 'Stop'
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$source = Join-Path $dir 'PrepareArtwork.cs'
$output = Join-Path $dir 'PrepareArtwork.exe'
& $csc /nologo /target:exe "/out:$output" /r:System.Drawing.dll /r:System.Xml.dll $source
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Built $output"
