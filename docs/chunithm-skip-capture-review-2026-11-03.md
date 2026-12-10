# Revisión de la primera captura de skip

Captura: `CHUNITHM Mate/bin/chuni-retry-logs/capture-20261104-014710-634-pid4840.tsv`, iniciada el 03-11-2026 a las 22:47:10 en Santiago (01:47:10 UTC del día siguiente). Se analizó una instantánea guardada en `mods/chunithm-retry-capture/build/`; la sesión del juego seguía abierta.

## Integridad y alcance

2754 filas de eventos, un marcador READY y 63 heartbeats. Sin marcadores LOST, LIMIT ni REFUSED en la instantánea. Se observaron tres intentos que llegaron a gameplay: índices nativos 0, 1 y 2. El segundo terminó con las marcas finish/skip en 1/1; los otros dos salieron de gameplay con 0/0. Esto distingue el skip observado, pero por sí solo no demuestra que las otras canciones se reprodujeran íntegras: faltan identidad/duración del chart y una clasificación de todas las causas de salida.

En `chuni-escape.log` hay tres skips posteriores a la investigación anterior:

| Petición (tick_ms) | Hasta RESET de la política |
| --- | --- |
| 1726751203 | 25,734 s |
| 1726820156 | 25,328 s |
| 1727996171 | 17,000 s |

Los dos primeros preceden al inicio de la nueva sonda; solo el tercero tiene transiciones detalladas en esta captura. RESET y selector utilizable son señales distintas.

## Desglose del skip instrumentado

Referencia: petición FN1 y activación nativa en tick 1727996171.

| Tiempo desde la petición | Observación |
| --- | --- |
| 0,000 s | Se solicita y consume TrackSkip |
| 0,016 s | PlayMusic entra en estados 17 y 18; flags 1/1 |
| 3,063 s | PlayMusic entra en estado 19 (PlayAfter) |
| 3,094 s | Estado 20 (Calc) |
| 3,110 s | Play entra en estado 12, resultados |
| 3,125 s | Inicialización de PlayMusicResult estado 0 |
| 7,266 s | El log de escape registra la confirmación automática de puntuación |
| 15,594 s | PlayMusicResult pasa al estado 1; track nativo ya avanzó de 1 a 2 |
| 16,610 s | Resultados estado 2; comienza el siguiente ciclo Play estado 0 |
| 17,094 s | Inicialización de PlaySelect, estado 3 |
| 18,250 s | PlaySelect entra en estado 4 |

La entrada al selector tarda 17,094 s. No se ha validado qué estado representa exactamente el primer input utilizable. Aproximadamente 13,5 s transcurren dentro del flujo de resultados; no todo ese tiempo puede atribuirse a animaciones, porque la sonda no desglosa los estados internos de puntuación, mapa, guardado o red. La diferencia entre la marca de entrada de resultados del log de escape y la de la sonda es esperable: observan momentos distintos de la misma transición.

## Consecuencias para retry y cupo

- Acelerar la detección de FN1 aportaría poco en este caso: la petición ya se activó en el mismo milisegundo.
- El siguiente objetivo concreto es el tramo de cierre de ~3 s y, sobre todo, la cadena interna de resultados. Todavía no hay un parche de temporizadores validado.
- El skip consumió una ocasión del contador nativo. Mantener cuatro canciones completas requiere un contador adicional, no basta con permitir continuar únicamente tras saltar.
- Las marcas 1/1 persisten durante resultados, selector y hasta PlayMusic estado 0 del siguiente intento. Se limpian en su estado 1. No debe clasificarse un nuevo intento mirando esas marcas desde el selector: heredaría el skip anterior.
- Un retry automatizado aún atravesaría el tramo anterior y la preparación de la siguiente canción. No se demostró una operación de reinicio directo.

No se cambiaron animaciones, retry, resultados ni reglas del crédito al revisar esta captura.

## Restauración de volumen solicitada

El usuario pidió volver al volumen anterior al cambio a 25 %. Se guardó de nuevo `audio.base_percent=50` en la configuración real del lanzador. Se verificó por lectura desde un proceso sin empaquetar. La instancia abierta de RythmFun debe cerrarse y reabrirse para recargarlo.

El helper independiente se dejó preparado para restaurar exactamente el archivo anterior (`8093961745A7648F380908992D1123A3A16F63EBDED2B98A74557AED230C79DE`) cuando terminen naturalmente CHUNITHM y el puente de volumen. El trabajador oculto de restauración tiene PID 31584; su estado está en `C:/Users/Public/RythmFun-restore50-helper.json` y los errores, si los hubiera, en `RythmFun-restore50-error.txt`. No se terminó ningún proceso del usuario.

La fuente y las pruebas de conversión del helper volvieron al 50 %; pasaron los perfiles instalados y 92 casos de conversión. La sesión analizada arrancó con base 0,25 y registró suspensión por cambio manual de Windows a las 22:53:46. El ajuste nativo llegó al máximo observado de 0,60. La base configurada se recarga en una sesión nueva; no se cambió el volumen global durante esta revisión.
