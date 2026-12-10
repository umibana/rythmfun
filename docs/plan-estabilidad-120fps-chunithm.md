# Plan de trabajo: estabilidad de 120 FPS en CHUNITHM

## Objetivo

Reducir las caídas durante canciones con muchas notas, slides y movimientos de air, manteniendo la lectura del chart y la respuesta de los controles. Priorizar una cadencia cercana a 8,33 ms por cuadro; el promedio de FPS por sí solo no basta.

La referencia del usuario es **Buriki no Dance, tercera canción de la sesión**, donde observó aproximadamente **96 FPS** en un tramo denso. Falta anotar dificultad y nivel del chart: «tercera canción» identifica su posición en la sesión, no la dificultad. No hay una marca temporal exacta.

## Entorno y trabajo previo

- Equipo ASUS ROG Ally RC71L, AMD Z1 Extreme, Windows, pantalla observada a 1920 × 1080 y 120 Hz.
- Juego en `C:/Users/Lost/Documents/Games/CHUNITHM Mate/`, ejecutable `bin/chusanApp.exe`, Direct3D 9, proceso x86.
- Se presenta como CHUNITHM Mate; el paquete del mod identifica su objetivo binario como **SDHD 2.50**. Verificar hash y compatibilidad real antes de reutilizar direcciones; no deducirlos del nombre de la carpeta.
- Lanzador usado: `bin/launch.bat`, normalmente a través de RythmFun. No usar el `game.bat` de la raíz: contiene acciones adicionales ajenas a esta prueba.
- Control TASOLLER Plus con firmware Supernova, en modo IO4 nativo: slider COM1, LEDs laterales COM20 y COM21. El usuario ya comprobó que el juego detecta los controles.
- RythmFun cede el slider al juego y mantiene lectura de botones FN. No hacer pruebas que reclamen los puertos del controlador mientras el juego esté activo.
- No cerrar ni cambiar el foco del juego durante una partida. Una solicitud UAC hizo que el juego se cerrara; preparar y elevar las herramientas antes de abrirlo.
- El usuario indica que el modo de rendimiento ya estaba activo durante la prueba. Una lectura de Windows «Silent» posterior a otra sesión no demuestra el modo durante la canción ni explica por sí sola los bajones.

## Hallazgos confirmados

1. `chuni-performance.dll` sigue cargándose desde el lanzador. Su INI conserva `enabled=1`, `disableBloom=1`, `disableBlur=1`. Los registros confirman supresión de bloom, sin errores de hook.
2. El mod actual **no implementa supresión de partículas**. Su código fuente y documentación están en `chuni-performance-2026-10-06.zip`, en la raíz del juego. Radial blur, DOF y FXAA tienen opciones independientes, pero no se observaron llamadas a esos efectos en los tramos revisados: activar esas opciones no es una solución demostrada.
3. La configuración de gráficos y 120 FPS no se modificó al instalar Supernova. Cambiaron las rutas y los modos de entrada/LED necesarios para el controlador. No hay una comparación controlada que demuestre o descarte una regresión por esa ruta.
4. PresentMon 2.6.0 completó una captura de 15 minutos y 105.984 cuadros. En la zona candidata todos los cuadros usan `Composed: Copy with GPU GDI`, con el juego en ventana.
5. En una ventana candidata de diez segundos próxima al aviso hay 1.151 cuadros: intervalo medio 8,69 ms, p95 11,04 ms, máximo 20,61 ms; GPU ocupada media 3,49 ms, p95 6,17 ms y máximo 10,07 ms. Solo cinco muestras de GPU ocupada exceden 8,33 ms. Esto permite sospechar picos gráficos, **pero no prueba saturación sostenida ni que las partículas sean la causa**.
6. En esa misma ventana el tiempo dentro de Present tiene media 7,64 ms y máximo 18,01 ms. Puede incluir sincronización y espera de colas; no atribuirlo automáticamente a cálculo de CPU ni a falta de potencia de GPU.

## Archivos para entregar al equipo

- Captura completa: `C:/Users/Lost/Downloads/Tasoller-Supernova/fps-analysis/chunithm-20261028-230420.csv`.
- Extracto candidato: `fps-analysis/buriki-dip-candidate.csv`, junto a la captura.
- Resumen: `fps-analysis/buriki-dip-summary.json`.
- Aviso del usuario y extracto del registro: `fps-analysis/buriki-no-dance-track3-observation.json` y `buriki-no-dance-track3-log.txt`.
- Registro continuo del mod: `bin/chuni-performance.log`.
- Configuración actual: `bin/chuni-performance.ini`, `bin/segatools.ini`, `bin/launch.bat`, `bin/chusanwide.ini`.
- Código y documentación del mod actual: `chuni-performance-2026-10-06.zip`.
- Notas previas en RythmFun: `docs/chunithm-fps-review-2026-10-28.md` y `docs/buriki-particle-investigation.md`.

El CSV exportado tiene una diferencia aproximada de tres horas frente al reloj observado. Correlacionar mediante offsets relativos desde el inicio y verificar la conversión antes de etiquetar un tramo. La ventana candidata no está confirmada como límite exacto de la canción.

## Fase 1: establecer una referencia reproducible

1. Registrar dificultad/chart de Buriki no Dance y fijar resolución, refresco, modo de potencia, conexión al cargador, velocidad de notas y mods.
2. Guardar hashes y copias de los archivos que se vayan a cambiar. Conservar un lanzador para volver al estado inicial.
3. Preparar PresentMon con permisos antes de abrir el juego. Capturar solo `chusanApp.exe`, con datos de CPU, GPU y presentación. No utilizar generación de cuadros para simular 120 FPS.
4. Repetir el mismo chart al menos tres veces, registrando comienzo y final de canción y un tramo denso comparable. Hacer una pasada de calentamiento y registrar por separado la primera ejecución.
5. Informar media, p95/p99, máximo, duración de las caídas y número de intervalos superiores a 12,5, 16,67 y 33,33 ms. Separar menús y cargas del gameplay. No usar `over_budget` del mod como contador de cuadros perdidos: también cuenta pequeñas variaciones por encima de 8,33 ms.

**Entrega:** referencia por canción/tramo y clasificación provisional de los bajones: carga gráfica, trabajo de CPU, esperas de presentación u otra causa pendiente.

## Fase 2: localizar controles de partículas y efectos de notas

1. Buscar primero opciones nativas verificables del juego/perfil que reduzcan efectos. Documentar exactamente qué se oculta y si reduce trabajo real de renderizado.
2. Si no existen, inspeccionar estáticamente el binario local y los recursos del chart. Hay referencias a `MaxParticleNum`, clases de partículas y `NotesEffectTableRecord`/`NotesCharaEffectTableRecord`; son pistas, no direcciones ni ajustes validados.
3. Distinguir efectos decorativos —chispas, destellos, estelas— de geometría de notas, recorrido de slides, indicadores de air y feedback de juicio. Confirmar qué rutas se ejecutan en los tramos problemáticos.
4. Evitar eliminar archivos o sustituir texturas por transparentes como supuesto arreglo: puede mantener el coste de simulación y las llamadas de dibujo. Evitar anular globalmente el sistema de partículas, que podría afectar señales esenciales u otras pantallas.

**Entrega:** mapa de efectos y propuesta técnica concreta, con límites de compatibilidad y elementos visuales que conservará. Si no se puede separar lo decorativo de lo esencial, explicar el límite antes de distribuir un parche.

## Fase 3: prototipo reversible de reducción selectiva

Solo después de identificar una ruta segura:

1. Crear una variante independiente del mod o un perfil de prueba; conservar el mod y lanzador originales.
2. Ofrecer modos `original`, `reducido` y, únicamente para efectos decorativos identificados, `desactivado`. Preferir limitar emisiones si evita acumulación sin perder información visual.
3. Mantener notas, slides, air, texto de juicio, audio, puntuación y lectura de entradas. No cambiar timing ni lógica de juego.
4. Si se usa código nativo, verificar hash del ejecutable, firmas y ABI antes de instalar hooks; rechazar versiones no compatibles. Documentar restricciones en vez de omitir verificaciones.
5. Evitar escrituras de registro y trabajo pesado por nota/cuadro. Hacer pruebas de política y compatibilidad apropiadas y una revisión del código antes de la prueba jugable.

**Entrega:** prototipo con instrucciones, configuración, código fuente y restauración verificable. No presentarlo como mejora demostrada todavía.

## Fase 4: comparación A/B con Buriki no Dance

1. Comparar original y reducido en el mismo chart/tramo, alternando el orden y haciendo al menos tres repeticiones por variante.
2. Mantener iguales todos los demás ajustes. Registrar especialmente el tramo denso que provocó la caída observada.
3. Comparar distribución de tiempos, frecuencia/duración de bajones y legibilidad. Comprobar feedback de tap/hold/slide/air y funcionamiento de LEDs, skip y controles.
4. Conservar el cambio solo si la mejora supera la variación entre repeticiones y no introduce regresiones visuales o de estabilidad. Si no mejora, restaurar la variante original y revisar la hipótesis.

**Entrega:** tabla A/B y recomendación sustentada. El objetivo es acercarse a 120 FPS estables; no garantizarlo a partir de una única canción o un promedio.

## Fase 5: presentación y otras causas, si persisten los bajones

Hacer estos experimentos por separado del cambio de partículas:

- Comparar el modo de ventana actual con una ruta de pantalla completa compatible, verificando refresco real, temporización y comportamiento de `chusanwide`. PresentMon debe confirmar qué modo de presentación se utiliza; cambiar `windowed` no demuestra por sí solo que haya exclusividad.
- Correlacionar pausas grandes con actividad de CPU, GPU, memoria/paginación, almacenamiento y frecuencias/temperaturas cuando se disponga de telemetría fiable. No interpretar una muestra tomada fuera del bajón como explicación de este.
- Si la correlación persiste con efectos/LEDs o lectura del controlador, investigar trazas de entrada/salida y comparar rutas de forma controlada, sin reflashear ni desactivar dispositivos como primer paso.
- Evaluar DXVK únicamente como experimento posterior y aislado: requiere verificar compatibilidad con D3D9, hooks y mods existentes; no hay una mejora demostrada para este equipo y juego.

**Entrega final:** configuración recomendada, evidencia por tramo, limitaciones conocidas, versiones/hashes e instrucciones para restaurar todos los cambios.

## Fuentes técnicas

- PresentMon y métricas: https://github.com/GameTechDev/PresentMon y https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md
- Compatibilidad de DXVK en Windows: https://github.com/doitsujin/dxvk/wiki/Windows
- La documentación y el código del mod local son la referencia para sus capacidades; no asumir que un mod público con nombre parecido implementa las mismas funciones.
