# Magical Timing Steps

Mod de presentación independiente para MAGICAL, con AquaMai JudgeAccuracyInfo activado. Conserva NUM, AVG, RAW y S.D. y añade debajo de cada AVG su equivalencia en pasos del menú de 0.1. Encabezado: PASOS DE 0.1. Ejemplo: AVG +0.28 → +3 pasos (+0.3).

Es un incremento aproximado respecto del B actual, no un valor absoluto para copiar como B. No cambia A/B, juicios, entradas, audio, puntuaciones ni datos de la cuenta. Para calibración general usa TAP; la equivalencia de SLD es solo aritmética y sus reglas de finalización no la convierten en una recomendación de ajuste global.

La conversión usa el promedio completo que AquaMai guarda en milisegundos, no el texto AVG redondeado. Frames = ms × 0.06. Pasos = redondear(frames × 10). Los empates exactos se redondean alejándose de cero: -0.05 exacto → -1 paso (-0.1). -0.049 → 0 pasos, aunque ambos puedan verse como -0.05 en el AVG original. -0.05 frames son aproximadamente -0.83 ms. Este valor pequeño no demuestra por sí solo que necesites cambiar B.

Conserva las celdas y coordenadas del juego; el texto secundario usa menor tamaño y autoajuste local, sin mover el tablero. Se actualiza una vez por tabla de resultados y restaura el texto/estilo nativos al liberar resultados o desactivar el mod. Si AquaMai no presenta la tabla detallada no añade texto. Un fallo restaura las celdas originales.

Con el juego cerrado, ejecutar `mods/timing-converter/install.ps1`. Compila contra las DLL instaladas, ejecuta 14 pruebas de conversión y comprueba campos de la tabla y ausencia de llamadas a entrada/audio/scores o escritura de A/B. Instala únicamente `Package/Mods/RythmFun.MagicalTimingSteps.dll` con respaldo y verificación de hash. Para retirarlo, cerrar el juego y apartar esa DLL.

La compilación y las pruebas estructurales no sustituyen la comprobación de legibilidad en la pantalla real de resultados.

Instalado en MAGICAL el 26/10/2026 a las 15:36, con respaldo y hash coincidente. Las pruebas de conversión y APIs pasaron; falta comprobar legibilidad en resultados reales.
