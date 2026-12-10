param(
    [string]$ChuniBin='C:\Users\Lost\Documents\Games\CHUNITHM Mate\bin',
    [string]$SdvxRoot='C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA'
)
$ErrorActionPreference='Stop'
if(Get-Process chusanApp,spice64,'RythmFun.HeadphoneVolume' -ErrorAction SilentlyContinue){throw 'Close Chunithm, SDVX and the volume bridge before installing'}
& (Join-Path $PSScriptRoot 'build.ps1')
$compiler=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$output=Join-Path $PSScriptRoot 'build'
& $compiler /nologo /platform:x64 /main:ProfileTests "/out:$output\ProfileTests.exe" "$PSScriptRoot\src\Policy.cs" "$PSScriptRoot\src\Bridge.cs" "$PSScriptRoot\tests\ProfileTests.cs"
if($LASTEXITCODE){throw 'Profile test compilation failed'}
& "$output\ProfileTests.exe" $ChuniBin $SdvxRoot
if($LASTEXITCODE){throw 'Installed game compatibility checks failed'}
$specs=@(
    @{Root=$ChuniBin; Script='launch.bat'; Anchor='pushd "%~dp0"'; Mode='chuni'},
    @{Root=$SdvxRoot; Script='Jugar-NABLA.cmd'; Anchor='if not defined NABLA_PCBID exit /b 1'; Mode='sdvx'}
)
$spiceConfig=Join-Path $SdvxRoot 'spicetools-nabla.xml'
$spiceText=[IO.File]::ReadAllText($spiceConfig)
$gameMatch=[regex]::Match($spiceText,'(?s)<game name="Sound Voltex">.*?</game>')
if(-not $gameMatch.Success){throw 'Sound Voltex configuration missing'}
$headphoneMatches=[regex]::Matches($gameMatch.Value,'<button name="Headphone"[^>]*/>')
if($headphoneMatches.Count -ne 1){throw 'Ambiguous headphone detection binding'}
$headphoneTag=$headphoneMatches[0].Value
[xml]$headphoneNode=$headphoneTag
if($headphoneNode.button.vkey -ne '255' -or $headphoneNode.button.devid -ne ''){throw 'Existing physical headphone detector must be reviewed before changing'}
if($headphoneNode.button.invert -notin @('false','true')){throw 'Unexpected headphone detector inversion'}
$enabledTag=$headphoneTag.Replace('invert="false"','invert="true"')
$spiceExpected=$spiceText.Replace($gameMatch.Value,$gameMatch.Value.Replace($headphoneTag,$enabledTag))
# Validate every launch script before touching either installation.
foreach($spec in $specs) {
    $path=Join-Path $spec.Root $spec.Script
    $text=[IO.File]::ReadAllText($path)
    $line='start "" /b "%~dp0RythmFun.HeadphoneVolume.exe" '+$spec.Mode
    if($text.Contains('RythmFun.HeadphoneVolume.exe') -and -not $text.Contains($line)){throw "Unexpected existing volume integration in $path"}
    if(-not $text.Contains($line) -and ([regex]::Matches($text,[regex]::Escape($spec.Anchor))).Count -ne 1){throw "Ambiguous launch anchor in $path"}
}
$stamp=Get-Date -Format 'yyyyMMdd-HHmmss'
if($spiceExpected -cne $spiceText) {
    Copy-Item -LiteralPath $spiceConfig -Destination ($spiceConfig+'.before-headphone-detect-'+$stamp)
    [IO.File]::WriteAllText($spiceConfig,$spiceExpected,[Text.UTF8Encoding]::new($false))
}
if([IO.File]::ReadAllText($spiceConfig) -cne $spiceExpected){throw 'Headphone detector readback mismatch'}
Write-Output 'VERIFIED: Sound Voltex virtual headphone detector always on (PC headphones)'
foreach($spec in $specs) {
    $path=Join-Path $spec.Root $spec.Script
    $text=[IO.File]::ReadAllText($path)
    $backup=$path+'.before-headphone-volume-'+$stamp
    Copy-Item -LiteralPath $path -Destination $backup
    $binary=Join-Path $spec.Root 'RythmFun.HeadphoneVolume.exe'
    if(Test-Path -LiteralPath $binary){Copy-Item -LiteralPath $binary -Destination ($binary+'.before-'+$stamp)}
    Copy-Item -LiteralPath "$output\RythmFun.HeadphoneVolume.exe" -Destination $binary -Force
    $line='start "" /b "%~dp0RythmFun.HeadphoneVolume.exe" '+$spec.Mode
    $expected=$text
    if(-not $text.Contains($line)) {
        $newline=if($text.Contains("`r`n")){"`r`n"}else{"`n"}
        $expected=$text.Replace($spec.Anchor,$spec.Anchor+$newline+$line)
        [IO.File]::WriteAllText($path,$expected,[Text.ASCIIEncoding]::new())
    }
    if([IO.File]::ReadAllText($path) -cne $expected){throw "Launch readback mismatch: $path"}
    if((Get-FileHash -LiteralPath $binary).Hash -ne (Get-FileHash -LiteralPath "$output\RythmFun.HeadphoneVolume.exe").Hash){throw "Binary readback mismatch: $binary"}
    Write-Output "INSTALLED $($spec.Mode): $path; backup=$backup"
}
