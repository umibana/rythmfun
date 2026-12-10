# RythmFun Magical Calibration

Pantalla de calibración exclusivamente para MAIMAI MAGICAL + OMNIMIX. DLL independiente de MelonLoader; no modifica AquaMai ni Assembly-CSharp, cuentas, scores o ajustes A/B.

## Uso

1. En la lista de canciones de **un jugador**, fuera de Opciones y transiciones, pulsa **F9**.
2. Elige un botón de prueba con las flechas ←/→ del teclado o los botones 8/1 del aro (por defecto se mide el 4).
3. Pulsa **Enter** o el **botón 4 del aro** para iniciar y suelta el control y la pantalla. Escucha 4 beats de preparación y sigue el ritmo con ese botón durante los siguientes 10 beats (100 BPM).
4. Cada hit muestra desfase en milisegundos: negativo = anticipado; positivo = atrasado. Los golpes duplicados no reemplazan el primero. Los omitidos se excluyen del promedio.
5. Al terminar verás promedio, cantidad válida y, con 10/10, un **B sugerido** en las unidades del menú del juego. Conserva el **A** mostrado al probar ese B. El panel no guarda ni cambia ningún ajuste. Si el resultado supera el rango B, lo indica en lugar de ofrecer una corrección incompleta.
6. **Enter / aro 4** repite al finalizar. **Backspace** cancela durante la prueba y cierra en reposo; **F9** cierra en cualquier momento. En reposo, **aro 5** cierra. Durante la medición, el panel indica el botón de cancelar: aro 5 normalmente, aro 6 si se está midiendo el 5, para no confundir cancelación con el golpe medido. Las pulsaciones no navegan por el menú durante la prueba; al cerrar se espera que se suelten.

La pérdida de foco cancela la medición. Entrar a Test, a un error, iniciar una partida o liberar la selección cierra el panel y detiene su audio/reloj. No puede abrirse durante una canción. F8 sigue siendo el panel independiente de efectos.

## Por qué el resultado corresponde al juego

La música de calibración es una pista ACB/AWB reproducida por **SoundManager**, el mismo reproductor CRI, dispositivo, modo exclusivo, buffers y ruteo que las canciones. No usa AudioSource de Unity, WebAudio ni el sonido de Windows por separado. El WAV original lleva 14 clicks en una sola pista, sin disparar un sonido por frame.

Replica el orden de arranque de la versión instalada: preparar música; **NotesManager.StartPlay(0)**; **UpdateTimer/GetCurrentMsec** en la fase de actualización del proceso; **StartMusic** al superar la espera nativa de 91 ms. Lee **InputManager.InGameButtonDown**, la misma cola de botones que TapNote/NoteBase, no GetButtonDown del menú ni HID crudo.

Los targets usan `beat + UserOption.GetAdjustMSec()` (A, incluido su sesgo nativo de +3.6 frames). La diferencia se pasa a **NoteJudge.GetJudgeTiming** con **GetJudgeTimingFrame** (B), tal como el tap nativo. Por ello se conserva el A actual y se propone `B actual + promedio_ms / (1000/60)`, redondeado a 0.1 frame dentro de -2.0..+2.0. Una unidad del menú son 16.67 ms; un paso de 0.1 son unos 1.67 ms. Las llamadas nativas también reciben los parches activos de AquaMai.

No es una medición aislada de latencia física: incluye anticipación personal, salida de audio y entrada. La lectura se muestrea por frames como el juego; mostrar decimales no significa resolución subframe. La carga de una canción puede introducir más variación que selección: comprueba el B sugerido jugando una canción conocida. No calibra por separado pantalla/táctil y no cambia A automáticamente.

## Verificación

`build.ps1` ejecuta pruebas del modelo (ventanas, signos, duplicados, omisiones, promedio y B), genera el WAV estéreo de 48 kHz, lo convierte mediante el MaiChartManager 26.3 instalado y decodifica el HCA resultante para comprobar que conserva duración/cadencia, metadatos de priming/padding y transientes dentro de un frame nativo. El HCA declara su propio priming de 128 muestras y padding de 896; no se añade una compensación arbitraria al reloj de notas.

Cecil comprueba en el ensamblado instalado las APIs y constantes de la ruta de audio/reloj/entrada/A/B, y en la DLL compilada las llamadas nativas y ausencia de reproductores alternativos o escritura de offsets. Es una verificación estructural, no una prueba de extremo a extremo del hardware. La DLL verifica hashes del ensamblado y audio al arrancar; un cambio de versión requiere reconstruir y revisar los contratos.

## Compilar / instalar / retirar

Con Sinmai cerrado:

```powershell
.\mods\magical-calibration\build.ps1
.\mods\magical-calibration\install.ps1
```

Usa el csc de Windows, las DLL del juego y MaiChartManager/ffmpeg ya instalados. No descarga dependencias. El instalador se limita a MAGICAL, respalda archivos previos y verifica hashes; revierte lo copiado si falla. Instala `Package/Mods/RythmFun.MagicalCalibration.dll` y `Package/UserData/RythmFun.MagicalCalibration/beat.acb` + `beat.awb`.

Para retirarlo, con el juego cerrado aparta la DLL. El audio puede conservarse. No modifica otros mods ni configuraciones.

## Estado verificado 26/10/2026

Compilación y 35 comprobaciones del modelo, 20 del audio codificado y contratos estructurales del juego/DLL correctos. Revisión independiente sin defectos críticos/importantes confirmados. Instalado solo en MAGICAL; hash de DLL instalada coincide con el build. Arranque propio: MelonLoader confirmó `Magical Calibration ready` a las 14:30:14, sin errores de inicio del mod. Cerrado normalmente a las 14:31:08; detenido únicamente el daemon de esa sesión.

Pendiente: uso real de F9 en selección, salida audible, retorno de preview/BGM, respuesta a foco/cancelación con hardware y transferencia del B sugerido a una canción. No se afirma verificación física ni de interfaz a partir de la compilación o del arranque.

## Diagnóstico de acceso F9 — actualización preparada

En el registro de la sesión de las 15:00, F9 llegó al mod tres veces y fue rechazado por el filtro de acceso. La versión 1.0.0 exigía submenú Music=0, aunque el juego tiene otras páginas de selección válidas (Genre, Difficulty, Option, etc.). Se reprodujo ese rechazo en una prueba del predicado original y se preparó 1.0.1 permitiendo las ocho páginas de selección estable, manteniendo bloqueo de transiciones, falta de foco y segundo jugador. Incluye diagnóstico del estado en cada petición F9. Pasaron 20 pruebas de acceso además de modelo, audio y contratos nativos.

El usuario luego confirmó que el panel de la versión instalada sí abrió y pidió cómo iniciar: actualmente requiere clic de ratón en Iniciar / Repetir. Los botones del aro solo registran los golpes una vez iniciada la prueba. La actualización 1.0.1 está compilada en build, pero NO se instaló porque la sesión del usuario sigue abierta. No se interrumpió su partida. Falta conocer cuál condición exacta rechazó sus primeros intentos; el log antiguo no incluyó sus valores.

## Versión 1.0.2 instalada — 26/10/2026 15:36
Navegación sin ratón instalada en MAGICAL con respaldo y hash verificado. 28 pruebas de controles, 20 de acceso, 35 del modelo, 20 de audio y contratos nativos correctos. La navegación está inactiva durante la medición salvo cancelación, y espera botones sueltos antes de comenzar. El teclado controla el panel; los golpes de la prueba siguen usando IO4. F9 sigue siendo la forma de abrir. La instalación sustituye las versiones 1.0.0/1.0.1 pendientes descritas en el historial. Validación física de estos controles pendiente.
