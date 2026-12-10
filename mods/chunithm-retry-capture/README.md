# Registro de CHUNITHM para investigar skip y retry

Preparado el 03-11-2026 para el ejecutable local SDHD 2.50 x86. La captura comienza automáticamente con el `bin/launch.bat` habitual. No inicia ningún juego por sí sola. El primer inicio con esta DLL todavía requiere validación jugable.

Registra transiciones de las máquinas `projGame`, track observado, total nativo, bytes de fin/skip y el control HeadphoneVolume del juego. Los valores son observaciones: aún no clasifican de forma definitiva una canción completa. No cambia las animaciones, retry, cupo del crédito ni los resultados.

## Próxima sesión

1. Cerrar y volver a abrir RythmFun antes de jugar: la base de CHUNITHM se restauró explícitamente al 50 % por petición del usuario tras probar el 25 %. La instancia que ya estaba abierta debe recargar ese ajuste.
2. Abrir CHUNITHM normalmente. Hacer dos o tres skips en juego normal individual y dejar al menos una canción hasta el final.
3. En selección, mover el volumen desde el menú del juego a dos o tres niveles.
4. Avisar cuando termine la sesión para analizar los archivos. La captura no necesita que el agente permanezca conectado.

Los archivos están en `C:/Users/Lost/Documents/Games/CHUNITHM Mate/bin/chuni-retry-logs/capture-<UTC>-pid<PID>.tsv`. Cada proceso usa un archivo nuevo. `bin/chuni-escape.log` registra las peticiones de skip con el mismo reloj monotónico. Los logs de volumen de sesiones de RythmFun están en el AppData Local real, `com.hans.rythmfunlauncher/audio/*/RythmFun-HeadphoneVolume.log`.

`# READY` confirma que se activó la sonda. `# REFUSED` indica incompatibilidad y no habilita hooks. `# LOST` o `# LIMIT` indican una captura incompleta. Hay un máximo de 100000 filas y una cola acotada; un trabajador separado escribe el archivo. Se conserva el retorno y LastError de las funciones observadas. Los callbacks del juego no escriben archivos.

Si se cambia el volumen de Windows durante la sesión, el puente respeta ese cambio y deja de seguir el control del juego hasta volver a abrirlo. La base se multiplica por la curva del juego; no equivale al mismo número del deslizador de Windows. Cambia la salida compartida del PC durante la sesión.

## Validación realizada

- Compilación x86 con Zig 0.13.0 y MinHook local 1.3.4.
- Carga en host de prueba incompatible: rechazo por hash registrado, sin activar los hooks.
- SHA256 del juego y bytes de ambas entradas de función comprobados en disco.
- DLL desplegada y argumento de inicio comprobados; backup del script conservado.
- Helper de volumen: pruebas de política, endpoint simulado, ciclo de sesión y 92 conversiones nativas pasaron. El helper independiente se ajustó a 25 %; las sesiones del lanzador usan el ajuste guardado y conservan la curva nativa sin duplicar atenuación.
- No se abrió el juego ni se modificó el volumen real para verificar esta preparación. No se afirma todavía una reducción del tiempo de skip o un retry funcional.

La sonda deriva de `CHUNITHM Mate/chuniqol-git/research/state/state_probe.cpp`. El script de compilación usa ese checkout para MinHook; no se distribuyen binarios del juego.

## Desactivar

Con CHUNITHM cerrado, quitar solamente ` -k "chuni-retry-capture.dll"` del comando `inject_x86` en `bin/launch.bat`, o ejecutar `install.ps1 -Uninstall` en un contexto que vea la instalación real. No restaurar un script completo sobre cambios posteriores. La DLL y los logs pueden permanecer sin cargarse.

El entorno de Codex tiene redirección de AppData. Los ajustes del lanzador se guardaron desde PowerShell sin empaquetar para modificar los cinco juegos reales y no la copia antigua de cuatro juegos. Los informes de instalación se conservan en `build/`.
