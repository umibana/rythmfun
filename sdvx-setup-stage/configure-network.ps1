$ErrorActionPreference = 'Stop'
$gameRoot = 'C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA'
$networkPath = Join-Path $gameRoot 'servidor-remoto.cmd'
if (Test-Path -LiteralPath $networkPath) {
    Copy-Item -LiteralPath $networkPath -Destination ($networkPath + '.backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
}
@'
@echo off
set "NABLA_URL=http://ea.ryu7w7.xyz/service/init"
set "NABLA_PCBID=01C72DABA426B472CC20"
'@ | Set-Content -LiteralPath $networkPath -Encoding ASCII
$profilePath = Join-Path $gameRoot 'spicetools-nabla.xml'
Copy-Item -LiteralPath $profilePath -Destination ($profilePath + '.backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
[xml]$profile = Get-Content -LiteralPath $profilePath -Raw
$options = $profile.SelectSingleNode('/games/game[@name="Sound Voltex"]/options')
foreach ($entry in @(@('url','http://ea.ryu7w7.xyz/service/init'),@('p','01C72DABA426B472CC20'))) {
    $option = $options.SelectSingleNode('option[@name="' + $entry[0] + '"]')
    if ($null -eq $option) {
        $option = $profile.CreateElement('option')
        $option.SetAttribute('name',$entry[0])
        $null = $options.AppendChild($option)
    }
    $option.SetAttribute('value',$entry[1])
}
$profile.Save($profilePath)
[xml]$verified = Get-Content -LiteralPath $profilePath -Raw
if ($verified.SelectSingleNode('/games/game/options/option[@name="url"]').GetAttribute('value') -ne 'http://ea.ryu7w7.xyz/service/init') { throw 'URL verification failed' }
if ($verified.SelectSingleNode('/games/game/options/option[@name="p"]').GetAttribute('value') -ne '01C72DABA426B472CC20') { throw 'PCBID verification failed' }
$networkText = Get-Content -LiteralPath $networkPath -Raw
if (-not $networkText.Contains('set "NABLA_PCBID=01C72DABA426B472CC20"')) { throw 'Launcher verification failed' }
$reportPath = Join-Path $gameRoot 'setup-report.json'
$report = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
$report.remaining = @($report.remaining | Where-Object { $_ -ne 'Remote server URL and PCBID' })
$report | Add-Member -NotePropertyName remote_network -NotePropertyValue 'Configured in dedicated Spice2x profile and launcher; connection not yet tested' -Force
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $reportPath -Encoding UTF8
'Remote URL and PCBID saved and verified in both profile and launcher. No server connection attempted.'
