$ErrorActionPreference='Stop'
$root='C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA'
$exe=Join-Path $root 'spice64.exe'
$result=Join-Path $root 'connection-retry-result.json'
try {
    foreach($process in @(Get-Process -Name spice64 -ErrorAction SilentlyContinue)) {
        if($process.Path -eq $exe) { Stop-Process -Id $process.Id -ErrorAction Stop; $process.WaitForExit(5000) | Out-Null }
    }
    $process=Start-Process -FilePath $exe -WorkingDirectory $root -ArgumentList '-cfgpath spicetools-nabla.xml -patchcfgpath nabla-patches.json -w -windowsize 540,960' -WindowStyle Hidden -PassThru
    @{success=$true;processId=$process.Id;started=(Get-Date -Format o);profile='spicetools-nabla.xml';diagnosticWindow=$true} | ConvertTo-Json | Set-Content -LiteralPath $result -Encoding UTF8
} catch {
    @{success=$false;error=$_.Exception.Message} | ConvertTo-Json | Set-Content -LiteralPath $result -Encoding UTF8
    throw
}
