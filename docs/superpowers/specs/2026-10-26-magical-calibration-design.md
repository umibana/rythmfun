# Calibración rítmica para MAGICAL

## Alcance
Pantalla propia dentro de MAIMAI MAGICAL + OMNIMIX. No se instala en CIRCLE+ ni Majdata. Mantiene IO4. Mide sincronización personal respecto de un beat, no latencia física aislada.

## Enfoque elegido
El usuario eligió pantalla propia mediante mod frente a un chart de calibración. Se propone una DLL independiente de MelonLoader, sin modificar AquaMai ni Assembly-CSharp, siguiendo el entorno del mod de efectos existente.

## Flujo propuesto
Abrir desde selección mediante F9 (F8 ya pertenece a efectos). Pantalla adaptada al área circular de un jugador. Iniciar, repetir y cerrar; no se abre durante una canción. Primera versión con acceso por teclado; acceso físico pendiente de definir si el usuario lo requiere.

4 pulsos de preparación, seguidos por 10 beats a 100 BPM. El usuario pulsa un único botón del aro elegido al iniciar. Audio sin señal visual rítmica durante la medición para evitar mezclar referencias. Programar el audio con reloj DSP, sin temporizadores de interfaz. Leer flancos mediante la ruta IO4 del juego. Confirmar la compatibilidad de las APIs instaladas antes de implementar.

Una pulsación por beat, asociada a su ventana temporal de medio intervalo a cada lado. Ignorar repeticiones y rebotes dentro de la misma ventana. Mostrar el desfase firmado de cada hit en ms (negativo: antes; positivo: después). Marcar omitidos sin inventar datos. Finalizar tras la última ventana aunque falten golpes.

Resultado: las 10 filas, promedio firmado de hits válidos y cantidad válida/10; indicar prueba incompleta cuando haya omitidos. Sin hits: sin promedio. Ofrecer repetir. No modificar offsets automáticamente ni guardar ajustes de juicio.

## Límites y comprobación
La medida incluye respuesta del jugador y latencias del audio y entrada. La precisión queda limitada por el muestreo del juego. No afirmar latencia física ni precisión subframe. Cancelar al perder foco, salir de selección o cerrar el panel. Detener audio propio y restaurar lo que se haya silenciado. Evitar acciones nativas de selección al pulsar durante la prueba. No tocar audio exclusivo ni preferencias persistentes.

Verificar asignación de beats, signos, promedio, omisiones, rebotes, cancelación y reinicio con pruebas de lógica. Compilar contra Unity 2018 y MelonLoader instalados. Instalar con copia previa y juego cerrado. Verificación visual y física dentro del juego necesaria para validar acceso, audio exclusivo, entrada, ausencia de acciones de menú y limpieza al salir.

## Aclaración aprobada sobre equivalencia con gameplay
El usuario pide conservar los delays del juego para trasladar el resultado al ajuste real. La inspección de la instalación confirma que no usa AudioSource/DSP para música: usa SoundManager/CRI, NotesManager y el buffer InGameButtonDown. Se reemplaza la propuesta inicial DSP por esas APIs nativas. La prueba replica el arranque nativo (NotesManager.StartPlay(0), UpdateTimer y StartMusic después de más de 91 ms), usa los targets del beat más UserOption.GetAdjustMSec (A), y llama NoteJudge.GetJudgeTiming con GetJudgeTimingFrame (B). Muestra ambos ajustes y una sugerencia B cuantizada en las unidades nativas, manteniendo A fijo. No modifica ninguno. Se verifica la equivalencia con el IL instalado y se invalida si cambian sus supuestos; la validación física sigue pendiente hasta probar en gabinete.
