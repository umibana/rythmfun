param(
    [Parameter(Mandatory=$true)][string]$Seed,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
# Run from an unpackaged PowerShell when Codex is installed through MSIX.
# This only reads Sonos topology and remembers discovered addresses; no playback changes.
try {
    $ip = [Net.IPAddress]::Parse($Seed)
    $bytes = $ip.GetAddressBytes()
    if ($bytes.Length -ne 4 -or -not ($bytes[0] -eq 10 -or ($bytes[0] -eq 192 -and $bytes[1] -eq 168) -or ($bytes[0] -eq 172 -and $bytes[1] -ge 16 -and $bytes[1] -le 31))) {
        throw 'Seed must be a private IPv4 address.'
    }
    $body = '<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:GetZoneGroupState xmlns:u="urn:schemas-upnp-org:service:ZoneGroupTopology:1"/></s:Body></s:Envelope>'
    $response = Invoke-WebRequest -UseBasicParsing -Uri "http://${Seed}:1400/ZoneGroupTopology/Control" -Method Post -ContentType 'text/xml' -Headers @{SOAPACTION='"urn:schemas-upnp-org:service:ZoneGroupTopology:1#GetZoneGroupState"'} -Body $body -TimeoutSec 3
    $envelope = [xml]$response.Content
    $topology = [xml]$envelope.SelectSingleNode('//*[local-name()="ZoneGroupState"]').InnerText
    $rooms = @(foreach ($group in $topology.SelectNodes('//ZoneGroup')) {
        $coordinator = @($group.ZoneGroupMember | Where-Object { $_.UUID -eq $group.Coordinator })[0]
        if ($null -eq $coordinator) { continue }
        $names = @($group.ZoneGroupMember | Where-Object { $_.Invisible -ne '1' } | ForEach-Object { $_.ZoneName })
        [ordered]@{id=[string]$group.Coordinator;name=($names -join ' + ');host=([Uri]$coordinator.Location).Host}
    })
    if ($rooms.Count -eq 0) { throw 'Sonos returned no groups.' }
    $folder = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'com.hans.rythmfunlauncher'
    $null = New-Item -ItemType Directory -Path $folder -Force
    $cachePath = Join-Path $folder 'sonos-devices.json'
    if (Test-Path -LiteralPath $cachePath) { Copy-Item -LiteralPath $cachePath -Destination ($cachePath + '.before-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
    [IO.File]::WriteAllText($cachePath, (ConvertTo-Json -InputObject $rooms -Depth 5), [Text.UTF8Encoding]::new($false))
    $result = [ordered]@{success=$true;cache=$cachePath;rooms=$rooms}
} catch {
    $result = [ordered]@{success=$false;error=$_.Exception.Message}
}
$json = $result | ConvertTo-Json -Depth 6
if ($ReportPath) { [IO.File]::WriteAllText($ReportPath, $json, [Text.UTF8Encoding]::new($false)) }
$json
if (-not $result.success) { exit 1 }
