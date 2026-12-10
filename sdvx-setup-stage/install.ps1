$ErrorActionPreference = 'Stop'
$gameRoot = 'C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA'
$docsRoot = 'C:\Users\Lost\Documents'
$stageRoot = $PSScriptRoot
$backupRoot = Join-Path $gameRoot ('setup-backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
New-Item -ItemType Directory -Path $backupRoot | Out-Null
foreach ($relative in @('spice64.exe','spicecfg.exe','prop\ea3-config.xml')) {
    $source = Join-Path $gameRoot $relative
    $destination = Join-Path $backupRoot $relative
    New-Item -ItemType Directory -Path (Split-Path $destination) -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination
}
foreach ($exe in @('spice64.exe','spicecfg.exe')) {
    Copy-Item -LiteralPath (Join-Path $stageRoot $exe) -Destination (Join-Path $gameRoot $exe)
}
$modulesRoot = Join-Path $gameRoot 'modules'
tar -xf (Join-Path $docsRoot 'ifs_layeredfs_4.1.zip') -C $stageRoot 64bit/ifs_hook.dll
if ($LASTEXITCODE -ne 0) { throw 'LayeredFS extraction failed' }
Copy-Item -LiteralPath (Join-Path $stageRoot '64bit\ifs_hook.dll') -Destination $modulesRoot
$modsRoot = Join-Path $gameRoot 'data_mods'
New-Item -ItemType Directory -Path $modsRoot -Force | Out-Null
tar -xf (Join-Path $docsRoot 'omnimix_7.3.7z') -C $modsRoot
if ($LASTEXITCODE -ne 0) { throw 'OmniMix extraction failed' }
$optionalRoot = Join-Path $gameRoot 'optional-fixes\shader'
New-Item -ItemType Directory -Path $optionalRoot -Force | Out-Null
tar -xf (Join-Path $docsRoot 'sdvx_shader_fix_dll.7z') -C $optionalRoot
if ($LASTEXITCODE -ne 0) { throw 'Shader extraction failed' }
$gpus = @(Get-CimInstance Win32_VideoController)
$nonNvidia = @($gpus | Where-Object { $_.Name -match 'AMD|Radeon|Intel' }).Count -gt 0
if ($nonNvidia) {
    Get-ChildItem -LiteralPath (Join-Path $stageRoot 'stubs\64') -Filter '*.dll' | ForEach-Object {
        $existing = Join-Path $modulesRoot $_.Name
        if (Test-Path -LiteralPath $existing) { Copy-Item -LiteralPath $existing -Destination $backupRoot }
        Copy-Item -LiteralPath $_.FullName -Destination $modulesRoot
    }
}
$configPath = Join-Path $gameRoot 'spicetools-nabla.xml'
if (-not (Test-Path -LiteralPath $configPath)) {
    @'
<?xml version="1.0" encoding="UTF-8"?>
<games><game name="Sound Voltex"><buttons>
<button name="Service" vkey="113" devid="" />
<button name="Test" vkey="112" devid="" />
<button name="Start" vkey="13" devid="" />
<button name="BT-A" vkey="68" devid="" />
<button name="BT-B" vkey="70" devid="" />
<button name="BT-C" vkey="74" devid="" />
<button name="BT-D" vkey="75" devid="" />
<button name="FX-L" vkey="67" devid="" />
<button name="FX-R" vkey="77" devid="" />
</buttons><analogs/><lights/><options>
<option name="k" value="modules/ifs_hook.dll" />
<option name="w" value="1" />
<option name="sp2x-windowsize" value="540,960" />
</options></game></games>
'@ | Set-Content -LiteralPath $configPath -Encoding UTF8
}
$patchList = Get-Content -LiteralPath (Join-Path $gameRoot 'patches\KFC-6a4f1ee9_79ef18.json') -Raw | ConvertFrom-Json
$profile = @{auto_apply=@('KFC:J:G:A:2026071400');patches_enabled=@();union_patches_enabled=@{};integer_patches_enabled=@{}}
function Get-PatchHash($patch) {
    $inputBytes = [Text.Encoding]::UTF8.GetBytes('KFC' + 'KFC-6a4f1ee9_79ef18' + $patch.name + $patch.description)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash($inputBytes))).Replace('-','').ToLowerInvariant() } finally { $sha.Dispose() }
}
$audioPatch = $patchList | Where-Object name -eq 'Audio Mode'
$profile.union_patches_enabled[(Get-PatchHash $audioPatch)] = 'WASAPI Shared (48kHz)'
$hzPatch = $patchList | Where-Object name -eq 'Valkyrie Mode 60Hz'
$profile.patches_enabled += Get-PatchHash $hzPatch
$profile | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $gameRoot 'nabla-patches.json') -Encoding ASCII
$common = '-cfgpath spicetools-nabla.xml -patchcfgpath nabla-patches.json'
@"
@echo off
cd /d "%~dp0"
spicecfg.exe $common
"@ | Set-Content -LiteralPath (Join-Path $gameRoot 'Configurar-NABLA.cmd') -Encoding ASCII
@"
@echo off
cd /d "%~dp0"
spice64.exe $common -ea
pause
"@ | Set-Content -LiteralPath (Join-Path $gameRoot 'Prueba-local-NABLA.cmd') -Encoding ASCII
@"
@echo off
cd /d "%~dp0"
if not exist servidor-remoto.cmd (
  echo Falta configurar la URL y el PCBID del servidor remoto.
  pause
  exit /b 1
)
call servidor-remoto.cmd
if not defined NABLA_URL exit /b 1
if not defined NABLA_PCBID exit /b 1
spice64.exe $common -url "%NABLA_URL%" -p "%NABLA_PCBID%"
pause
"@ | Set-Content -LiteralPath (Join-Path $gameRoot 'Jugar-NABLA.cmd') -Encoding ASCII
$report = @{
    game=$gameRoot;backup=$backupRoot;gpu=@($gpus | Select-Object Name,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate)
    amd_intel_stubs_installed=$nonNvidia
    omnimix_files=@(Get-ChildItem -LiteralPath (Join-Path $modsRoot 'omnimix') -Recurse -File).Count
    shader_fix='Available in optional-fixes/shader; not enabled (Wine-specific config)'
    remaining=@('Remote server URL and PCBID','Analog device bindings and in-game knob calibration','Audio output format 48kHz and actual boot validation')
}
$report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $gameRoot 'setup-report.json') -Encoding UTF8
$report | ConvertTo-Json -Depth 5
