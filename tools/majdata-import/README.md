# Importar charts de majdata a maimai

Importador local para la instalación SDEZ 1.66 preparada con AquaMai y
CustomOptionFolders. Convierte los ZIP de `Package/majdata` a
`Package/options/C001`, dentro del género `majdata` (100).

## Uso en esta instalación

1. Cierra el juego.
2. Copia los nuevos ZIP a `Package/majdata`, directamente en esa carpeta.
3. Ejecuta `Importar majdata.bat` desde la carpeta principal del juego.
4. Revisa el informe en `Package/majdata/import-reports` y abre el juego.

Desde Rythm Fun, abre **Opciones → Charts de maimai (majdata)** para importar,
actualizar el listado de canciones y revisar las dificultades instaladas. La
entrada del juego debe apuntar al `start.bat` preparado. Ese arranque ejecuta
la preparación incremental de imágenes también cuando se abre desde el launcher.

Los ZIP deben contener `maidata.txt`, `track.mp3`/`.wav`/`.ogg` y, preferentemente,
`bg.jpg`/`.png`/`.jpeg`, en el mismo directorio interno. No necesitas extraerlos.
Las subcarpetas, incluyendo `_duplicates`, no se importan.

El registro `Package/majdata/import-state.json` permite omitir contenido ya
importado, incluso si cambia el nombre del ZIP. Consérvalo junto con C001.
Los archivos originales se conservan. Un ZIP que tenga un chart incompatible
queda en el informe para corregirlo; no se instala como una canción vacía.

El importador elimina secciones `inote` completamente vacías de la copia enviada
al conversor. Si la validación original rechaza el chart, aplica una sola
compatibilidad estrecha: añade `h` a cabezas de hold sin marcador (`3[8:1]`)
únicamente dentro de `inote`, y sólo usa esa copia si vuelve a validar completa.
El ZIP original no cambia; el informe conserva los errores iniciales y el
número de marcadores añadidos. No corrige otros errores ni descarta charts.
Las advertencias de conversión quedan en los informes, incluidas las
limitaciones de MA2 frente a efectos de Majdata. La dificultad Easy de Simai no
tiene una ranura equivalente nativa.

## Herramientas

La instalación incluye Python y MaiChartManager en `Modding-tools`, fuera de
carpetas temporales. No necesita una cuenta ni una conexión para convertir.
Para otra instalación preparada, usa Python 3.10 o posterior y la distribución
oficial completa de [MaiChartManager 26.3](https://github.com/MuNET-OSS/MaiChartManager/releases/tag/v26.3):

```powershell
python tools/majdata-import/import_majdata.py --package "C:\Games\maimai\Package" --mcm-dir "C:\Tools\MaiChartManager_26.3.0.0"
```

No basta con copiar este script a una instalación sin configurar: C001 necesita
su género, portada de categoría, catálogo de orden combinado y el mod que lo
carga y limita la selección a dificultades existentes.

Las fuentes de los mods están en
[chuniqol, SDEZ 1.66](https://github.com/umibana/chuniqol/tree/main/sdez-1.66):
`CustomOptionFolders` (carga de C001 y dificultades disponibles),
`CustomArtworkCache` (texturas reutilizadas), `NativeTitleLevel` y
`DiscordRichPresence`. Sus scripts de compilación requieren las referencias de
la instalación local del juego; esas DLL del juego no se distribuyen aquí.

## Preparación incremental de portadas

Compila el preparador y copia el ejecutable junto al importador:

```powershell
& tools/majdata-import/artwork-cache/build.ps1
Copy-Item tools/majdata-import/artwork-cache/PrepareArtwork.exe 'C:\Games\maimai\Modding-tools\majdata-import\artwork-cache\PrepareArtwork.exe'
```

Crea primero la carpeta de destino. En el `start.bat` del juego, antes de
iniciar Sinmai, añade esta comprobación (conserva las demás opciones del arranque):

```bat
if exist "%~dp0Modding-tools\majdata-import\artwork-cache\PrepareArtwork.exe" (
  "%~dp0Modding-tools\majdata-import\artwork-cache\PrepareArtwork.exe" --package "%~dp0Package"
  if errorlevel 1 echo Artwork preparation reported errors; starting with available artwork.
)
```

Instala también `CustomArtworkCache.dll` en `Package/Mods` con el juego cerrado.
El preparador conserva los originales y guarda portadas de 512×512 y miniaturas
de 128×128 en `Package/majdata-cache/artwork`. Sólo convierte imágenes nuevas,
modificadas o con derivados ausentes/dañados. El mod reutiliza las texturas
durante la sesión y evita la decodificación repetida de AquaMai. Consulta
[formatos, pruebas y recuperación de la caché](artwork-cache/README.md).

## Conversión y sincronización

Cada conversión se prepara fuera del catálogo activo. Antes de instalar se
comprueban los charts, audio e IDs libres. Se conserva la lista de canciones
existente y se añaden sus entradas; las copias de seguridad permiten recuperar
el orden anterior. Los datos de preparación se conservan en `majdata/_work`.

Se utiliza `Legacy` y la compensación de audio calculada por MaiChartManager,
`chartPaddings.Legacy - first`, para conservar la sincronización y el margen
de entrada. La portada de selección usa el ID completo de música.

## Verificación del importador

```powershell
python -m unittest discover -s tools/majdata-import -p "test_*.py" -v
```
