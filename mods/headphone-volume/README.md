# Volumen de audífonos: Chunithm y SOUND VOLTEX

## Ajuste vigente — restauración del 03-11-2026

El usuario encontró demasiado bajo el máximo con 25 % y pidió volver al nivel anterior. La base guardada de CHUNITHM vuelve a **50 %**. Cerrar y reabrir RythmFun para que recargue el ajuste. La fuente del helper independiente vuelve también a mitad de amplitud; su binario anterior se restaura al terminar naturalmente la partida y el puente abiertos. Detalles y estado: [revisión de captura](../../docs/chunithm-skip-capture-review-2026-11-03.md).

## Cambio anterior a 25 % — 03-11-2026

El usuario pidió **25 % de base para CHUNITHM**. Se guardó `audio.base_percent=25` en la entrada real de RythmFun y se ajustó el helper independiente de CHUNITHM a un cuarto de amplitud. Las sesiones del lanzador conservan la curva nativa y aplican la base configurada una sola vez. Cerrar y reabrir el lanzador que estaba abierto para recargar el ajuste. Los párrafos del 31-10 describen el anterior valor de 50 %.

Los registros de la sesión del 03-11 mostraron inicio con `base=0.5`, seguido de suspensión por un cambio manual del volumen de Windows. El seguimiento desde el juego vuelve al iniciar otra sesión. Pasaron las pruebas de política, endpoint, sesión y perfiles instalados con los 61 niveles de CHUNITHM, interpolación y SDVX; no se cambió el volumen real durante la verificación.

## Control desde el lanzador — 31-10-2026

El editor separado de cada juego incluye **Sonido → Volumen base** (0–100 % de amplitud). Chunithm conserva 50 % por defecto y los demás 100 %. El lanzador lleva el helper integrado; durante una sesión toma su mutex antes de abrir el juego para que los helpers de los scripts no acumulen otra atenuación. El modo `--session` combina la base configurada con la curva nativa sin sumar el 50 % fijo del modo independiente. Maimai conserva AquaMai VolumeSync. Los juegos genéricos al 100 % no necesitan helper ni control de hardware.

La sesión aplica su base antes de abrir el juego y restaura al finalizar, incluso si se fuerza el cierre del juego o falla su apertura. El helper vive fuera del Job Object del juego y detecta la salida del proceso real del lanzador. Respeta cambios manuales de Windows. Si falla la lectura nativa después de activarse, mantiene la última atenuación hasta terminar; los errores transitorios de inicialización se reintentan. Un cambio de salida suspende ajustes y conserva el dispositivo capturado para restaurarlo al final.

Se verificaron pruebas con endpoint simulado y una sesión real sin abrir juegos: -8.130312 → -14.15091 → -8.130312 dB con base 50 %. La comparación audible entre juegos queda pendiente. Las instrucciones del modo independiente siguen debajo.

Puente local instalado el 29-10-2026 para audífonos conectados al PC. Usa el control original de cada juego y la salida predeterminada multimedia de Windows. En SDVX, el nivel máximo equivale al volumen de Windows al comenzar la sesión. Desde el 31-10-2026, Chunithm añade una atenuación de 6.02 dB (mitad de amplitud) en todos sus niveles porque el usuario lo encuentra demasiado fuerte; conserva la curva y el recorrido de su control original. Los niveles inferiores atenúan respecto a ese límite. No simula teclas multimedia ni abre una interfaz de volumen.

El usuario confirmó respuesta audible del control en Chunithm. La nueva base de Chunithm está compilada, probada e instalada; queda pendiente comparar su volumen percibido con maimai. No se afirma que ambos tengan igual sonoridad. Maimai mantiene su configuración. Se deshizo la reducción global de 3 dB aplicada inicialmente por error y se verificó la restauración a 58 % (-8.130312 dB).

Verificación del ajuste del 31-10: pasaron las pruebas de política, ciclo del endpoint y perfiles instalados (92 casos de lectura/conversión); los ejecutables desplegados coinciden con el compilado. No se pudo repetir `tests/verify_native.py` porque no hay Python ejecutable disponible en esta sesión. Los binarios nativos y sus tablas no se modificaron.

El ajuste afecta a **toda esa salida de Windows**, incluidos otros programas que reproduzcan audio simultáneamente. No controla por separado altavoces y audífonos si comparten el mismo dispositivo. No cambia el silencio de Windows.

## Instalación aplicada

- CHUNITHM Mate: `bin/launch.bat` inicia `RythmFun.HeadphoneVolume.exe chuni` antes del juego.
- SDVX NABLA: `Jugar-NABLA.cmd` inicia `RythmFun.HeadphoneVolume.exe sdvx` antes de Spice.
- En el bloque Sound Voltex de `spicetools-nabla.xml`, Headphone queda en `vkey=255`, dispositivo vacío e `invert=true` (Spice lo identifica como «always on»). Simula audífonos conectados para habilitar su control original: el jack del PC no envía detección al gabinete emulado. El resto de entradas se conserva. Tiene su propio backup `.before-headphone-detect-<fecha>`.
- Cada carpeta contiene su copia del mismo ejecutable. Los scripts conservan todos sus comandos anteriores.
- Backups de ambos scripts: sufijo `.before-headphone-volume-20261029-142351`.

Maimai usa su propia función AquaMai VolumeSync, documentada en [maimai-headphone-volume.md](../../docs/maimai-headphone-volume.md); no necesita este puente.

## Funcionamiento

El helper es una aplicación oculta .NET Framework de 64 bits. Espera hasta tres minutos por el proceso y módulo exactos, comprueba el SHA256 del archivo y solo abre el proceso con permisos de lectura. No inyecta DLLs ni escribe memoria del juego.

Chunithm: lee el control global HeadphoneVolume AISAC (ID 4) en RVA `0x181cb18`, cuyo setter nativo está en VA `0xa9cdb0`. Convierte el control de 0.00 a 0.60 usando los 61 niveles de `PlayOptionHeadphoneTableRecord.bin`, también protegido por hash. El máximo nativo representa ganancia 1; nivel 0 representa ganancia 0.01. Admite el ejecutable instalado con SHA256 `bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800`.

SDVX: el setter nativo de tres volúmenes en RVA `0x262f50` limita y guarda el tercer argumento en el byte RVA `0xb932a6`. Usa la tercera tabla nativa de atenuación, con 31 niveles; 0 se lleva al mínimo del dispositivo, 29 y 30 no atenúan. Admite `modules/soundvoltex.dll` con SHA256 `c2d1b5e08953994dd5fe658d8a574ea74db625103f5ea4eb53e72038b95d0b83`. Las otras dos tablas corresponden a sonido/woofer y no se usan para el puente.

Consulta el ajuste a 10 Hz, exige tres muestras iguales y controla el endpoint con `IAudioEndpointVolume.SetMasterVolumeLevel`, en dB. Mantiene el modo de audio existente. Verifica soporte de volumen por hardware, necesario para audio exclusivo; el dispositivo Realtek local lo admite. La curva se suma al volumen inicial en dB y se limita al rango del hardware. No agrega buffers de audio.

Al cerrar el juego restaura el volumen previo si todavía conserva su último valor. Si modificas manualmente el volumen de Windows, se detiene y conserva tu nuevo ajuste; la integración vuelve a activarse al abrir el juego otra vez. Si falla la lectura una vez activo, restaura el volumen y se detiene. Antes de la primera activación espera por un ajuste nativo válido mientras el proceso siga abierto. Los valores intermedios del suavizado nativo de Chunithm se interpolan en su curva. Un cambio de dispositivo predeterminado detiene el puente y restaura el dispositivo anterior. Un mutex impide que dos puentes controlen la salida al mismo tiempo. Una actualización del juego o de su tabla desactiva el puente hasta revisar la nueva versión.

Cerrar por la fuerza el **helper**, apagar el equipo o un fallo fatal de su proceso puede impedir que ejecute la restauración. Cerrar por la fuerza el **juego** sí se detecta y restaura normalmente.

## Verificación y prueba pendiente

`build.ps1` compila y ejecuta pruebas de conversión, límites, datos inválidos y detección de ajustes manuales. `install.ps1` añade comprobación de hashes, los 61 niveles de Chunithm y 31 de SDVX leídos mediante ReadProcessMemory en memoria de prueba, y acceso al endpoint real **sin cambiar su volumen**. `tests/verify_native.py` verifica las instrucciones y los 31 valores de atenuación contra los binarios instalados.

Prueba al iniciar cada juego desde RythmFun:

1. Abre el menú original de volumen de audífonos y compara varios niveles durante la selección de canciones.
2. Comprueba el cambio audible y que no aparezca el indicador de Windows.
3. Cierra el juego y comprueba que Windows recupere el volumen anterior.
4. Revisa `RythmFun-HeadphoneVolume.log` junto al ejecutable: `WAIT`, `ATTACHED`, `ACTIVE` y `EXIT`; `STOP` explica una incompatibilidad o un ajuste manual.

No se han iniciado los juegos ni cambiado el volumen real durante las comprobaciones automáticas. La integración se considera preparada e instalada, pendiente de validación jugable.

## Recompilar / deshacer

Desde la raíz: `powershell -File mods/headphone-volume/install.ps1`, con ambos juegos cerrados. Compila, comprueba compatibilidad y guarda nuevos backups. Requiere .NET Framework incluido en Windows.

Para deshacer, con los juegos y helper cerrados, quita únicamente la línea `start "" /b "%~dp0RythmFun.HeadphoneVolume.exe" ...` de cada script y devuelve el Headphone de Sound Voltex a `invert=false`. Esto conserva cambios posteriores de otros trabajos (por ejemplo, el bloque de partículas de Chunithm). Los backups completos también están disponibles, pero no deben restaurarse sobre cambios posteriores que quieras mantener. El ejecutable puede quedar en la carpeta: no se inicia si el script no lo llama. No hay cambios en el launcher, controladores, firmware, ejecutables de juegos ni preferencias de audio de Spice/Segatools.
