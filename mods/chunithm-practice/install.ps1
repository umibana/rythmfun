param(
 [Parameter(Mandatory)][string]$SourceDll,
 [Parameter(Mandatory)][string]$ExpectedDllHash,
 [string]$GameBin='C:\Users\Lost\Documents\Games\CHUNITHM Mate\bin',
 [string]$ConfigPath=(Join-Path $PSScriptRoot 'chuni-practice.ini'),
 [string]$ReportPath=(Join-Path $PSScriptRoot 'build/install-result.json'),
 [switch]$WaitForExit
)
$ErrorActionPreference='Stop'
try {
 if(Get-Process chusanApp -ErrorAction SilentlyContinue){
  if(!$WaitForExit){throw 'Close CHUNITHM before installing'}
  @{ok=$false;status='waiting_for_natural_game_exit'} | ConvertTo-Json | Set-Content -LiteralPath $ReportPath -Encoding UTF8
  while(Get-Process chusanApp -ErrorAction SilentlyContinue){Start-Sleep -Seconds 2}
 }
 $GameBin=(Resolve-Path -LiteralPath $GameBin).Path
 $exe=Join-Path $GameBin 'chusanApp.exe'
 if((Get-FileHash -LiteralPath $exe).Hash -ne 'BF5F17754A191210DEB52E685EE9C2246EE907010A9FEC436CA4B6B76EEF9800'){throw 'Unsupported game executable'}
 if((Get-FileHash -LiteralPath $SourceDll).Hash -ne $ExpectedDllHash){throw 'Staged DLL hash mismatch'}
 $launch=Join-Path $GameBin 'launch.bat';$launchHash=(Get-FileHash -LiteralPath $launch).Hash
 $launchText=[IO.File]::ReadAllText($launch)
 foreach($module in @('chuni-escape.dll','chuni-tracks.dll','chuni-premium.dll')){
  if(!$launchText.Contains('-k '+$module) -and !$launchText.Contains('-k "'+$module+'"')){throw "Missing required module: $module"}
 }
 $escapeConfig=Join-Path $GameBin 'chuni-escape.ini'
 if([IO.File]::ReadAllText($escapeConfig) -notmatch '(?im)^enabled\s*=\s*1\s*$'){throw 'Existing escape module disabled'}
 $target=Join-Path $GameBin 'chuni-escape.dll'
 $originalHash=(Get-FileHash -LiteralPath $target).Hash
 $backupRoot=Join-Path (Split-Path $GameBin) 'chuni-practice-backups'
 $backup=Join-Path $backupRoot ((Get-Date -Format 'yyyyMMdd-HHmmss-fff')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8))
 New-Item -ItemType Directory -Force $backup | Out-Null
 $backupDll=Join-Path $backup 'chuni-escape.dll'
 $targetConfig=Join-Path $GameBin 'chuni-practice.ini'
 if(Test-Path -LiteralPath $targetConfig){Copy-Item -LiteralPath $targetConfig -Destination (Join-Path $backup 'chuni-practice.ini')}
 Copy-Item -LiteralPath $escapeConfig -Destination (Join-Path $backup 'chuni-escape.ini')
 # Preserve the working escape configuration and every launcher command.
 $configText=[IO.File]::ReadAllText($ConfigPath)
 if($configText -notmatch '(?m)^enabled=1\s*$' -or $configText -notmatch '(?m)^fast_skip=1\s*$'){throw 'Unexpected practice configuration'}
 $staged=Join-Path $GameBin 'chuni-escape.practice-staged.dll'
 Copy-Item -LiteralPath $SourceDll -Destination $staged -Force
 if((Get-FileHash -LiteralPath $staged).Hash -ne $ExpectedDllHash){throw 'Local staging mismatch'}
 if(Get-Process chusanApp -ErrorAction SilentlyContinue){throw 'Game started during staging; restart installer after closing it'}
 # Atomic replacement with a non-null backup name; never overwrite a loaded DLL.
 [IO.File]::Replace($staged,$target,$backupDll)
 try {
  [IO.File]::WriteAllText($targetConfig,$configText,[Text.UTF8Encoding]::new($false))
  if((Get-FileHash -LiteralPath $target).Hash -ne $ExpectedDllHash){throw 'Installed DLL mismatch'}
  if([IO.File]::ReadAllText($targetConfig) -cne $configText){throw 'Installed config mismatch'}
  if((Get-FileHash -LiteralPath $launch).Hash -ne $launchHash){throw 'Launcher changed during installation'}
 } catch {
  Copy-Item -LiteralPath $backupDll -Destination $target -Force
  throw
 }
 $manifest=@{ok=$true;status='installed';dll=$target;dllHash=$ExpectedDllHash;previousDllHash=$originalHash;backup=$backup;config=$targetConfig;launchUnchanged=$true;runtimeValidated=$false}
 $manifest | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $backup 'manifest.json') -Encoding UTF8
 $manifest | ConvertTo-Json | Set-Content -LiteralPath $ReportPath -Encoding UTF8
} catch {
 @{ok=$false;status='failed';error=$_.ToString()} | ConvertTo-Json | Set-Content -LiteralPath $ReportPath -Encoding UTF8
 throw
}
