# CHUNITHM: skip rápido y cuatro canciones completas

Implementado para la instalación local SDHD 2.50 x86 y desplegado el 04-11-2026. Sustituye `bin/chuni-escape.dll`, conservando ESC, FN1 y el puente de entrada usado por `chuni-premium.dll`. No requiere cambiar el arranque: ya cargaba esa DLL.

## Comportamiento

- En juego normal individual, el crédito termina tras **cuatro canciones completadas**. No exige una puntuación mínima: usa el criterio nativo de todas las notas procesadas.
- Skip manual, skip automático y fallo antes del final no consumen una de esas cuatro ocasiones. El número nativo de track sigue avanzando.
- Ejemplo: skip, completa, skip, completa, completa, completa termina el crédito después de seis intentos y cuatro canciones completas.
- Tras un skip manual, se reducen dos esperas específicas: PlayFinish de 3000 a 150 ms y aceptación de puntuación de 1000 a 100 ms. El juego conserva sus callbacks, resultados, limpieza y operaciones de red.
- Las otras animaciones y operaciones del juego siguen ejecutándose. La reducción real del tiempo hasta el selector aún debe medirse en partida; no se afirma un tiempo de retry ni un reinicio directo de canción.

El cambio no altera los resultados que el juego guarda ni el volumen. La base de volumen permanece restaurada al 50 %.

## Configuración y registro

`CHUNITHM Mate/bin/chuni-practice.ini`:

```ini
[practice]
enabled=1
fast_skip=1
```

Son dos interruptores independientes: **1 = activado; 0 = desactivado**. El archivo instalado incluye comentarios que explican cada uno. `enabled=0` devuelve el criterio nativo de fin de crédito. `fast_skip=0` conserva las esperas originales. Para desactivar ambos mods, poner ambos valores a 0. Los cambios se leen al volver a abrir CHUNITHM. La configuración existente `chuni-escape.ini` debe conservar `enabled=1` para cargar la función de skip.

En `bin/chuni-escape.log`:

- `READY practice`: el módulo se activó.
- `PRACTICE finish ... all_notes=1 skip=0 completed=N/4`: una canción completa contabilizada.
- `PRACTICE finish ... skip=1`: un skip que no consume el cupo.
- `PRACTICE credit ... end=0/1`: decisión de continuar o terminar.
- `PRACTICE fast ...`: se aplicó una de las dos reducciones de espera.
- `REFUSED` o `ERROR`: no se pudo activar; revisar antes de interpretar el conteo.

La sonda ya instalada sigue escribiendo los archivos de `bin/chuni-retry-logs`. Estos permiten comparar la próxima sesión con el skip instrumentado de 17,094 segundos hasta la entrada del selector.

### Traza de temporizadores (diagnóstico)

`timer_trace=1` en `[practice]` crea `bin/chuni-timer-trace-AAAAMMDD-HHMMSS.tsv` con cada llamada a los dos inicializadores de temporizador nativos (`0x1022FC0` = A, `0x1205CB0` = B): tick, dirección de retorno del caller, objeto, duración pedida y duración aplicada. Sirve para atribuir esperas fijas a callsites exactos cruzándola con `chuni-retry-logs`. No modifica ninguna espera; los hooks solo añaden a un anillo y un hilo aparte escribe el archivo (corte a 96 MB). Añadida el 17-11-2026, compilada de forma cruzada y sin ejecutar los hosts de prueba.

## Validación

Pasaron las pruebas de secuencias del contador, incluidos 30 skips seguidos de cuatro canciones completas, fallos anticipados, callbacks repetidos, cambio de crédito y modos no compatibles. Los tests fuerzan las aserciones incluso con compilación optimizada.

El host x86 de prueba ejercita los adaptadores nativos con objetos simulados y sus offsets reales: verifica los dos grafos de propietarios, caller exacto, modo, vtables, tiempo de caducidad, señal de finalización, exclusión de skip y preservación de LastError y EDX:EAX en temporizadores no seleccionados. Una carga de DLL en un ejecutable incompatible fue rechazada antes de instalar hooks.

Se comprobaron el SHA256 exacto del ejecutable, siete prologues, tres callsites y las exportaciones de la DLL. La revisión independiente no encontró problemas importantes. Los informes de compilación/despliegue están en `build/`.

**Pendiente de validación jugable:** clasificación del final completo y reinicio del contador entre créditos reales, reducción de tiempo medida y comportamiento visual. Las pruebas simuladas y estáticas no sustituyen esa comprobación. No se inició una partida automáticamente.

## Integración y límites

La función de fin de crédito se modifica solo para su llamada desde resultados normales, con identidad del manager y sesión verificadas. Los otros modos y callers conservan el resultado original. El módulo espera a que `ChuniTracksStatus` confirme la inicialización de la DLL existente de cuatro tracks, evitando interferir con su comprobación de instrucciones.

La finalización se observa antes de PlayAfter/Calc con el predicado nativo de notas, no con las marcas que permanecen activas en selección. El total reportado tiene un límite nativo de nueve, pero el vector ordinario de resultados crece a `rawTrack+1`; los accesos de cuatro slots identificados pertenecen a batalla en red. Las referencias estáticas están en `research-credit.md` y `research-timers.md`.

## Compilar y revertir

`build.ps1 -ZigPath <Zig 0.13.0>` usa MinHook del checkout local ChuniQOL y compila la DLL y sus hosts de prueba. `verify_native.py` comprueba el perfil instalado sin cargar el juego.

El instalador guarda la DLL anterior, configuración y manifiesto bajo `CHUNITHM Mate/chuni-practice-backups/`. Para volver al comportamiento anterior, con el juego cerrado, restaurar `chuni-escape.dll` desde el respaldo cuyo `previousDllHash` es `2EFA6508D816C26880DC8BBCFA0B765FB6B058D533BB10CE2409E329A5D0D5EC`. La configuración nueva puede permanecer: la DLL anterior no la usa. No restaurar un launch.bat antiguo: este cambio no lo modificó.
