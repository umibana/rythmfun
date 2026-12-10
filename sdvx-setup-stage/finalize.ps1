$ErrorActionPreference = 'Stop'
$gameRoot = 'C:\Users\Lost\Documents\KFC-2026071400\SOUND VOLTEX NABLA'
@'
NABLA - configuracion inicial (2026071400)

Usa Configurar-NABLA.cmd para editar este perfil de Spice2x.
Usa Prueba-local-NABLA.cmd para probar sin servidor ni guardado de progreso.
Usa Jugar-NABLA.cmd cuando se hayan configurado URL y PCBID.
Acepta la solicitud de administrador de Spice2x al iniciar.

Teclado provisional: F1 Test, F2 Service, Enter Start, D/F/J/K BT-A/B/C/D,
C/M FX-L/FX-R. Los knobs NO tienen teclas asignadas.
Mando: vincular botones con Bind. En Analogs, seleccionar el dispositivo y
los ejes VOL-L/VOL-R. Calibrar despues en Test > I/O CHECK > CALIBRATION SETTINGS.

Perfil en spicetools-nabla.xml, parches en nabla-patches.json.
Ventana 540x960; WASAPI Shared 48kHz; compatibilidad Valkyrie 60Hz.
Monitor detectado: AMD Radeon Graphics, 1920x1080, 120Hz.
LayeredFS 4.1 carga data_mods/omnimix (501 archivos) sin reemplazar data.
Shader fix disponible en optional-fixes/shader, desactivado por estar dirigido
a Wine. Los stubs de NVIDIA necesarios para AMD estan en modules.

Verificacion: log confirma ambos parches autoaplicados, LayeredFS inicializado,
OmniMix detectado y audio WASAPI Shared inicializado correctamente a 48000Hz.
Prueba diagnostica realizada con -runas user; no valida una partida completa
ni el arranque normal elevado. Falta calibracion fisica y servidor remoto.

Para servidor-remoto.cmd (crear cuando esten los datos):
@echo off
set "NABLA_URL=URL_ENTREGADA_POR_EL_SERVIDOR"
set "NABLA_PCBID=PCBID_ENTREGADO_POR_EL_SERVIDOR"

No compartas tu PCBID ni tu numero de tarjeta. La prueba local no guarda perfiles.
Se conservaron respaldos de ejecutables y ea3-config.xml en setup-backup-*.
La direccion de red original sigue en ea3-config.xml; Prueba-local y Jugar
usan opciones explicitas. Usa siempre los lanzadores preparados.

Guia: https://re-two-torial.xyz/games/konami/sdvx/7_nabla/setup/
'@ | Set-Content -LiteralPath (Join-Path $gameRoot 'LEEME-configuracion.txt') -Encoding UTF8
$reportPath = Join-Path $gameRoot 'setup-report.json'
$report = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
$report.remaining = @('Remote server URL and PCBID','Analog device bindings and in-game knob calibration','Complete gameplay and elevated launch validation')
$report | Add-Member -NotePropertyName verification -NotePropertyValue @('Patch auto apply confirmed','LayeredFS 4.1 initialized','OmniMix detected','WASAPI Shared 48000Hz initialized successfully') -Force
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $reportPath -Encoding UTF8
$expected = @('modules\ifs_hook.dll','modules\nvcuda.dll','modules\nvcuvid.dll','modules\nvEncodeAPI64.dll','data_mods\omnimix\others\music_db.merged.xml','Jugar-NABLA.cmd','Configurar-NABLA.cmd','Prueba-local-NABLA.cmd')
foreach ($relative in $expected) {
    if (-not (Test-Path -LiteralPath (Join-Path $gameRoot $relative))) { throw "Missing: $relative" }
}
[xml](Get-Content -LiteralPath (Join-Path $gameRoot 'spicetools-nabla.xml') -Raw) | Out-Null
foreach ($exe in @('spice64.exe','spicecfg.exe')) {
    if ((Get-FileHash -LiteralPath (Join-Path $PSScriptRoot $exe)).Hash -ne (Get-FileHash -LiteralPath (Join-Path $gameRoot $exe)).Hash) { throw "Hash mismatch: $exe" }
}
'Verified installation files, XML and Spice2x hashes.'
