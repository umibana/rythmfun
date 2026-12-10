# Investigación: retry, skip rápido y cuatro canciones completas

Fecha: 2026-11-03. Investigación de archivos y registros existentes; no se inició el juego ni se modificaron ejecutables, DLL, configuración o memoria. No hay una implementación ni una mejora de velocidad verificada.

## Comportamiento solicitado

El número de track avanza en cada intento, incluido un skip. El crédito termina después de cuatro canciones reproducidas hasta el final. Un skip no consume una de esas cuatro ocasiones. Esto reemplaza, para este nuevo trabajo, la restricción histórica de conservar el límite nativo después de un skip.

Interpretación de trabajo: terminar la canción cuenta aunque la puntuación sea baja; una interrupción anticipada no cuenta. Excluir una canción del cupo del crédito no implica eliminar su resultado del perfil o del servidor. El usuario describió el cupo, no una política nueva de persistencia.

Ejemplo: skip, completa, skip, completa, completa, completa → seis intentos, cuatro canciones completas, fin del crédito.

## Evidencia local

Instalación: `C:/Users/Lost/Documents/Games/CHUNITHM Mate/`. Ejecutable SDHD 2.50 x86 con SHA256 `bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800`, comprobado en la investigación anterior de esta conversación.

Fuentes principales en `chuniqol-git/`: `src/escape/dllmain.cpp`, `src/escape/policy.h`, `src/tracks/dllmain.cpp`, `docs/TRACKS.md`, `research/notes/esc.md`, `research/notes/results.md`, `research/notes/rich-presence.md`. Los apuntes antiguos contienen una variante de crédito infinito que fue retirada; el código actual tiene prioridad sobre esa descripción histórica.

- El skip actual reproduce la salida nativa de TrackSkip en el evaluador BB51E0. Conserva PlayFinish, PlayAfter, cálculo y resultados.
- El puente ChuniEscapeInputFilter ya envía confirmaciones de resultados. No elimina las esperas de disponibilidad, animaciones ni operaciones asíncronas.
- `chuni-tracks.dll` cambia el total base de tres a cuatro. No distingue canciones completas de canciones interrumpidas.
- El contador nativo está documentado en `managerImpl+0x20`; B17DF0 decide el fin del crédito y su llamada desde DF5025 participa en la salida de resultados. Son referencias de investigación previa, no direcciones revalidadas mediante desensamblado en este pase.
- El mod de tracks rechaza modificaciones de los bytes iniciales de B17DF0. Hay que coordinar ambos mods; añadir un detour allí puede provocar rechazo según el orden de carga.

## Qué dicen los tiempos

Análisis del archivo existente `bin/chuni-escape.log`: 148 secuencias con ARM y RESET emparejados. El tiempo ARM→RESET tiene media de 21,412 s, mínimo de 16,531 s y máximo de 36,719 s. El registro acumulado puede contener distintas sesiones o revisiones; no es una prueba controlada de la versión actual.

En las ocho secuencias más recientes:

- Entrada en resultados (`outer=12 child=0`): 3,187–3,218 s después de ARM.
- Primera confirmación automática registrada (`CEEF3B`): 7,218–7,250 s después de ARM.
- RESET de la política: 21,609–27,547 s después de ARM.

La activación del skip aparece en el mismo milisegundo que ARM en esos ocho casos. Por tanto, el retraso observable está después de la petición. RESET significa que la política dejó el flujo esperado o agotó su plazo; no demuestra por sí solo que el selector ya esté visible. Tampoco permite atribuir todo el tramo restante a animaciones: faltan los estados internos de resultados, audio y red.

## Vías a investigar

1. **Acelerar el skip existente.** Instrumentar las esperas de PlayFinish y los estados internos de resultados; localizar inicialización y consumo de temporizadores. Reducir únicamente demoras visuales o de confirmación tras un skip, conservando callbacks de liberación, cálculo y guardado. Es la vía con más código y evidencia local reutilizable. No hay todavía una duración objetivo demostrada.
2. **Retry mediante el flujo normal.** Recordar canción y dificultad, realizar el skip acelerado y volver a iniciar esa selección. Requiere verificar selección, ajustes y carga. Puede reducir acciones manuales, pero seguirá pagando el coste del flujo y de la recarga.
3. **Retry directo durante gameplay.** Investigar una operación nativa de reinicio. No está identificado un contrato que reinicie audio, notas, juicios, combo y objetos de partida. Escribir un estado de selección o poner a cero el tiempo no reproduce necesariamente la limpieza y preparación correctas.

## Cupo independiente de cuatro canciones

La propuesta técnica es conservar el contador de intentos y mantener otro contador por crédito de canciones realmente finalizadas. La decisión de continuar o terminar consultaría el segundo, solo en juego normal individual. No basta con continuar después de un skip: tras varios saltos, también hay que permitir continuar después de una canción completa cuando el contador nativo ya pasó de cuatro pero el de canciones completas aún no llegó a cuatro.

Hay que verificar la señal de fin natural frente a skip manual, skip automático y fallo anticipado; contabilizar una sola vez por intento; reiniciar el contador al iniciar otro crédito; y comprobar límites internos, presentación de TRACK/FINAL TRACK y progresión cuando se superan cuatro y siete intentos. Tampoco basta con aumentar un total a un número grande, porque eso no establece el fin tras exactamente cuatro canciones completas.

## Siguiente evidencia necesaria

- Una traza controlada desde pulsación hasta selector utilizable y, para retry, hasta el inicio de notas.
- Identificación de los estados que consumen los ~3 s iniciales y los tiempos posteriores a la confirmación de resultados.
- Verificación de la señal de canción completa, del incremento de track y de todos los consumidores relevantes del límite.
- Pruebas de secuencias con skips consecutivos, skip en el cuarto intento, más de siete intentos y cierre exactamente tras la cuarta canción completa.

El inspector estático disponible requiere Capstone, que no está instalado en el Python accesible del runtime. No se instalaron dependencias en este pase. No se hizo una nueva validación de instrucciones del ejecutable.
