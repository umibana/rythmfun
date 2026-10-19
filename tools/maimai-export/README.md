# Extractor independiente de maimai DX NET

Herramientas independientes y motor compartido con la integración de cuenta de
Rythm Fun. Estos comandos no modifican la instalación del juego ni el JSON de
referencia y tampoco importan datos automáticamente en AquaDX. El launcher incluye
su propia ventana de NET; los comandos siguientes siguen disponibles para repetir
conversiones y verificar capturas guardadas.

## Preparar

Requiere Node.js 20 o posterior y los `Music.xml` de una instalación local de maimai.
Desde la raíz del repositorio:

```powershell
node tools/maimai-export/prepare.mjs --game "C:\Users\Lost\Documents\Games\MAIMAI CIRCLE+\Package" --template "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ.json"
```

Abre `generated/maimai-extractor.html` en Helium y sigue sus instrucciones.
El archivo contiene el extractor completo; no necesita un servidor ni extensiones.
La extracción se ejecuta desde la consola de **tu pestaña autenticada de maimai**.
El programa no lee cookies ni extrae credenciales. Las seis consultas (perfil y
cinco dificultades) van exclusivamente al mismo origen `https://maimaidx.jp`.
Las consultas de puntuaciones se separan por 1,2 segundos; se puede cancelar.

La página permite descargar por separado:

- `AquaDX_maimai2_export_<nombre>_DXNET_scores.json`: formato incremental
  `userMusicList[].userMusicDetailList`, reconocido por AquaNet para añadir récords
  conservando el perfil existente.
- `AquaDX_maimai2_export_<nombre>_DXNET_informe.json`: registros capturados,
  canciones desconocidas/ambiguas y límites de la exportación.

Se usa la plantilla **solo como esquema**: sus valores de identidad, acceso,
estadísticas, opciones, inventario y partidas se borran antes de generar la herramienta.
No se incluyen rutas locales ni datos de tu cuenta de AquaDX en la página generada.

## Qué verifica y qué falta

- Usa coincidencias de título Unicode normalizado y tipo STD/DX, conservando los
  IDs de los `Music.xml`. Si varios IDs coinciden, intenta resolver por género;
  si no puede, los incluye en el informe y no adivina.
- Excluye los IDs de Utage y canciones personalizadas; una canción oficial nueva
  ausente en tu instalación aparecerá como no encontrada.
- Conserva porcentajes con cuatro decimales en la unidad entera de AquaDX.
- Convierte rango, FC/FC+/AP/AP+ y FS/FS+/FSD/FSD+/SYNC.
- El DX score se exporta cuando está visible en la página; si no aparece, queda
  en cero y se cuenta en `missingDxScore` del informe.
- Las páginas pueden mostrar canciones sin jugar; se omiten si no tienen porcentaje.
- La descarga automática recoge récords. No reconstruye el rating ni el historial,
  ni modifica opciones, personajes o inventario en el servidor.
- Detiene la extracción ante una sesión caducada, HTML desconocido, valores
  inválidos o duplicados. Una captura parcial se ofrece separada y nunca como
  una exportación AquaDX completa.
- No sobrescribe archivos automáticamente: ofrece descargas con sufijo `_DXNET`.

**Verificado:** los 468 récords de la primera exportación están guardados en la
cuenta de destino; sus diez campos coinciden exactamente con el JSON original.
Las capturas personales no se versionan.

**Diagnóstico de la primera importación:** el JSON anterior tenía forma de perfil
completo y valores no extraídos en cero. AquaDX reemplazó el perfil con esos valores.
`playerRating` se usa directamente para el rating; el resumen de rangos, actividad
y canciones recientes usa `userPlaylogList`, no `userMusicDetailList`. Un historial
vacío da estadísticas vacías aunque los récords estén guardados. Las listas B35/B15
usan además `recent_rating` y `recent_rating_new` en `userGeneralDataList`.

La exportación incremental es ahora el formato predeterminado. El snapshot de
diagnóstico con secciones vacías requiere `--mode snapshot` y **no debe importarse
como perfil completo**.

Limitación de AquaDX: su importación incremental combina `syncStatus` por máximo
numérico, aunque SYNC (`5`, participación) es inferior a los hitos Full Sync
(`1`–`4`). Al combinar esos estados puede mostrar una insignia incorrecta. El
archivo conserva el estado observado; la reparación de perfil completo sí usa
el orden semántico y conserva el hito más fuerte de la base.

## Verificación local

```powershell
node --test tools/maimai-export/*.test.mjs
```

Las pruebas cubren conversión, precisión, límites de rango, identidad de la
plantilla, ambigüedades, duplicados y valores no disponibles.
`browser-tests.html` agrega seis comprobaciones con DOM real y fixtures sintéticas
para los iconos de NET, tipo STD/DX, canciones sin jugar y páginas de error.

## Convertir una captura local

`convert-capture.mjs` permite repetir la conversión de una captura de observaciones
del DOM sin volver a acceder a la cuenta. La captura contiene únicamente nombre,
rating visible y filas de canciones (títulos, género, textos de puntuación e imágenes).
No contiene cookies, credenciales ni los parámetros ocultos de los formularios.
Las cinco dificultades deben estar presentes, con sus listas cargadas completas.

```powershell
node tools/maimai-export/convert-capture.mjs --capture tools/maimai-export/generated/live-capture.json --catalog tools/maimai-export/generated/catalog.json --template "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ.json" --out "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ_DXNET_scores.json"
```

El conversor rechaza archivos de salida existentes. Las capturas y resultados
personales permanecen en `generated/` (ignorado por Git) o en Descargas.

## Reparar el perfil usando una exportación previa de la misma cuenta

`profile.mjs` combina observaciones verificadas con un archivo de base explícito.
Conserva historial, fechas, opciones y datos no extraídos de esa base; comprueba
que el nombre de la cuenta coincida. Importa rating visible, contador de partidas,
opciones con un campo compatible, personajes y cosméticos con IDs locales únicos.
Los niveles y despertares se obtienen de NET. Los personajes con nombres repetidos
se distinguen por su zona. La formación solo cambia si los cinco IDs se resuelven.
No cambia retrospectivamente el rating de partidas ni inventa historial.

```powershell
node tools/maimai-export/repair-profile.mjs --base "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ.json" --scores "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ_DXNET.json" --research tools/maimai-export/generated/extended-research.json --metadata tools/maimai-export/generated/item-metadata.json --out "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ_DXNET_v2.json"
```

Este archivo es un **perfil completo**, para revisar antes de reemplazar datos en
AquaDX. Su inventario y demás secciones representan la combinación de la base y
los datos observados. El pico de rating se conserva como el máximo entre la base
y el rating actual: es un límite inferior, no un pico histórico extraído de NET.
La nueva exportación de perfil todavía requiere una prueba de importación.

La investigación adicional está en `generated/extended-research.json`: perfil,
personajes, colecciones, mapas visibles, opciones y los últimos 50 registros reales.
La composición oficial del rating está restringida al plan Standard Course de NET.
No se elude ese requisito. Los rangos de servidor no se trasladan entre servicios.

## Incorporar el historial reciente real

Los detalles de las últimas 50 partidas sí están disponibles con esta cuenta.
La captura `generated/detailed-history.json` contiene únicamente datos visibles
del detalle: fecha, canción, dificultad, score, rating, juicios y combos. No contiene
cookies ni credenciales. `history.mjs` verifica fecha y timestamp de la URL visible,
las cinco filas de juicios y su suma contra el total de notas. Distingue la fila
Touch vacía de Standard de datos incompletos. Las canciones sin ID único se omiten
y se informan. Las partidas existentes se conservan y no se duplican.

```powershell
node tools/maimai-export/merge-history.mjs --base "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ_DXNET_v2.json" --history tools/maimai-export/generated/detailed-history.json --catalog tools/maimai-export/generated/catalog.json --totals tools/maimai-export/generated/verified-totals.json --out "C:\Users\Lost\Downloads\AquaDX_maimai2_export_ＬＯＳＴ_DXNET_v3.json"
```

Esta versión sigue siendo un perfil completo. No recrea toda la vida de la cuenta:
el resumen de AquaDX solo reflejará el historial disponible más el de la base.
Accuracy, rangos, FC/AP y combo máximo se calculan de esas partidas; pueden diferir
de los logros de los mejores scores. El campo DX Score del perfil usa
`userData.totalDeluxscore`. Se encontró el total actual de NET en
`ranking/totalDeluxeScore/`: 707.714. Se guarda en `generated/verified-totals.json`
y solo se aplica con `--totals`, verificando nombre de cuenta y URL de origen.
Si no se proporciona, se conserva el total de la base. No se sustituye por la suma
de récords ni por la suma del historial parcial.
Los campos del protocolo no visibles usan valores neutros del esquema. No se
copian ubicación, compañeros, personajes históricos, versión ni modalidad de otra
partida. La v3 conserva los 468 récords NET y todo el contenido del perfil v2.

Fórmula de Accuracy consultada en
[GameHelper](https://github.com/MewoLab/AquaDX/blob/v1-dev/src/main/java/icu/samnyan/aqua/net/games/GameHelper.kt).

Referencias del contrato de importación:
[ImportDataAction](https://github.com/MewoLab/AquaDX/blob/v1-dev/AquaNet/src/pages/Home/ImportDataAction.svelte),
[ImportController](https://github.com/MewoLab/AquaDX/blob/v1-dev/src/main/java/icu/samnyan/aqua/net/games/ImportController.kt),
[GameApiController](https://github.com/MewoLab/AquaDX/blob/v1-dev/src/main/java/icu/samnyan/aqua/net/games/GameApiController.kt).

Referencias de estructura HTML consultadas (código propio, sin copiar el extractor):
[colector de myjian](https://gist.github.com/myjian/e161f14b5ab6319a006a221fbed87dd7)
y [parser de maimai.py](https://api.maimai.turou.fun/maimai_py/utils/page_parser.html).
