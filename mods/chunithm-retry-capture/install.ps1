param(
    [string]$GameBin='C:\Users\Lost\Documents\Games\CHUNITHM Mate\bin',
    [string]$DllPath=(Join-Path $PSScriptRoot 'build/chuni-retry-capture.dll'),
    [switch]$Uninstall,
    [string]$ReportPath=(Join-Path $PSScriptRoot 'build/install-result.json')
)
$ErrorActionPreference='Stop'
try {
    if(Get-Process chusanApp -ErrorAction SilentlyContinue){throw 'Close CHUNITHM before installing the diagnostic'}
    $launch=Join-Path $GameBin 'launch.bat'
    $text=[IO.File]::ReadAllText($launch)
    $token=' -k "chuni-retry-capture.dll"'
    $lines=@([regex]::Matches($text,'(?m)^inject_x86[^\r\n]*chusanApp\.exe[^\r\n]*'))
    if($lines.Count -ne 1){throw 'Ambiguous x86 game launch command'}
    $new=$text
    $backup=$null
    if($Uninstall) {
        $new=$text.Replace($token,'')
    } else {
        $exe=Join-Path $GameBin 'chusanApp.exe'
        if((Get-FileHash -LiteralPath $exe).Hash -ne 'BF5F17754A191210DEB52E685EE9C2246EE907010A9FEC436CA4B6B76EEF9800'){throw 'Unknown game executable'}
        $expectedHash=(Get-FileHash -LiteralPath $DllPath).Hash
        $dest=Join-Path $GameBin 'chuni-retry-capture.dll'
        if(Test-Path -LiteralPath $dest){Copy-Item -LiteralPath $dest -Destination ($dest+'.before-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))}
        Copy-Item -LiteralPath $DllPath -Destination $dest -Force
        if((Get-FileHash -LiteralPath $dest).Hash -ne $expectedHash){throw 'Installed DLL hash mismatch'}
        if(!$lines[0].Value.Contains($token)) {
            $new=$text.Replace($lines[0].Value,$lines[0].Value.Replace(' chusanApp.exe',$token+' chusanApp.exe'))
        }
        New-Item -ItemType Directory -Force (Join-Path $GameBin 'chuni-retry-logs') | Out-Null
    }
    if($new -cne $text){
        $backup=$launch+'.before-retry-capture-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff')
        Copy-Item -LiteralPath $launch -Destination $backup
        [IO.File]::WriteAllText($launch,$new,[Text.UTF8Encoding]::new($false))
    }
    if([IO.File]::ReadAllText($launch) -cne $new){throw 'Launch command readback mismatch'}
    if(!$Uninstall -and !$new.Contains($token)){throw 'Capture argument missing'}
    if(!$Uninstall -and $new.Replace($token,'') -cne $text.Replace($token,'')){throw 'Unexpected launcher change'}
    @{ok=$true;uninstalled=[bool]$Uninstall;launch=$launch;backup=$backup;dllHash=$expectedHash;logs=(Join-Path $GameBin 'chuni-retry-logs');runtimeValidated=$false} | ConvertTo-Json | Set-Content -LiteralPath $ReportPath -Encoding UTF8
} catch {
    @{ok=$false;error=$_.ToString()} | ConvertTo-Json | Set-Content -LiteralPath $ReportPath -Encoding UTF8
    throw
}
