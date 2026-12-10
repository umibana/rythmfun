# CHUNITHM: perfiles experimentales de efectos

Primer prototipo para la instalación local **SDHD 2.50 / CHUNITHM Mate**. Usa una modificación reversible de `data/db/NotesEffectTableRecord.bin`, compatible en principio con el mod de bloom/blur ya instalado. No necesita otra DLL ni hooks. **Pendiente de verificar en partida; no hay una mejora de FPS demostrada.**

| Perfil | Cambio |
| --- | --- |
| `original` | Restaura la tabla original, byte por byte. |
| `reduced` | Sustituye las referencias a los estallidos comunes `EF_Tap_bomb` y `EF_Flick_bomb` por el ID nativo `NONE` (0). Conserva los estallidos air. |
| `off` | Lo anterior más las variantes de estallido de acierto `EF_Air_Bomb` y `EF_AirDown_Bomb` (IDs 29–42). |

Los nombres indican perfiles selectivos: `off` **no apaga todos los efectos** y `reduced` **no significa 50 % de emisión**. No se reduce el ancho de los efectos de air ni se sustituyen texturas por transparentes. Se retiran referencias a recursos completos de estallido; queda pendiente confirmar cuánto trabajo evita el motor en partida.

Las columnas 11, 12 y 13 se conservan, incluidas las referencias a reacción, texto de juicio y `EF_Slide_Keep`. Se preserva íntegro el registro Mine, porque el estallido compartido podría dar feedback de daño. También se conservan `NotesCharaEffectTableRecord.bin`, geometría de notas y air, efectos de continuidad de airhold, keybeams, finalizaciones AirBounce/AirLadder, puntuación, audio, entrada, timing, resolución, presentación y todos los archivos del mod de bloom/blur. La preservación de archivos/referencias se verifica automáticamente; la legibilidad y el comportamiento del motor requieren la prueba visual del usuario.

## Configuración persistente

El archivo instalado es **`CHUNITHM Mate/bin/chuni-particles.ini`**:

```ini
[particles]
enabled=1
mode=reduced

[families]
tap=1
flick=1
air=1
```

`enabled=0` restaura el original sin olvidar el modo seleccionado. `mode=original`, `reduced` u `off` elige el perfil. En `[families]`, `0` conserva siempre esa familia y `1` permite que el perfil la suprima. `air=1` solo retira estallidos air cuando el modo es `off`. Las familias describen recursos, no tipos de nota: `tap` también controla usos de `EF_Tap_bomb` en hold, slide o air action.

El instalador añade una llamada previa a `bin/launch.bat`, guardando su original. Al iniciar desde RythmFun se lee el INI y se aplica antes de iniciar el daemon/juego. **Cerrar el juego, editar y volver a iniciar**; no hay cambio en caliente ni trabajo de este código durante la partida. Un INI inválido o una instalación incompatible impiden ese arranque y muestran el motivo. El runtime Python local debe seguir disponible.

## Aplicar y restaurar

Con CHUNITHM cerrado, desde la raíz de RythmFun:

```powershell
# Preparar solamente; no cambia la instalación del juego.
.\mods\chunithm-performance\set-profile.ps1 -PrepareOnly

# Instalar el INI y su lectura automática en el arranque habitual.
.\mods\chunithm-performance\set-profile.ps1 -Install

# Aplicar el INI ahora, sin abrir el juego.
.\mods\chunithm-performance\set-profile.ps1

# Restaurar el original y retirar la llamada añadida al lanzador.
.\mods\chunithm-performance\set-profile.ps1 -Uninstall
```

`-Mode original/reduced/off` permite una aplicación puntual sin editar el INI; el siguiente arranque vuelve a respetar el INI. Para desactivar persistentemente usa `enabled=0` o `mode=original`. La retirada conserva INI, scripts y backups para recuperación; no ejecuta borrados recursivos. Para volver a instalar tras retirar la llamada, utiliza el paquete existente o aparta primero la carpeta `bin/chuni-particles`.

El script usa Python 3 sin paquetes externos; encuentra el runtime local de Codex o acepta `-PythonPath`. Se puede indicar otra ruta con `-GameRoot`, pero solo admite los hashes exactos documentados en `effect_profile.py`. No reutiliza direcciones del ejecutable ni aplica parches de memoria.

`build/profiles/manifest.json` registra todos los campos cambiados, offsets, hashes y recursos implicados. Los perfiles se derivan siempre del original comprobado, sin acumular reducciones. El instalador rechaza un ejecutable/tablas incompatibles, un original corrupto, una tabla modificada por otro mod o un juego en ejecución. Antes de cada cambio guarda la tabla actual y un manifiesto en `CHUNITHM Mate/chuni-performance-backups/particles-<fecha>-<id>/`; luego sustituye un único archivo de forma atómica y comprueba el resultado. No borres el paquete original mientras pruebes las variantes.

Si no puedes ejecutar el script de restauración, con el juego cerrado copia `bin/chuni-particles/profiles/original/data/db/NotesEffectTableRecord.bin` sobre el archivo homónimo del juego y restaura `launch.bat` desde el backup `particles-install-*` indicado al instalar (o elimina solamente las cuatro líneas entre los comentarios `RythmFun selective particles`). El SHA256 original debe ser `032c4a6ba86e27605097a59e284b68a8142a0dcc9b2b518088b008c549253809`. Los backups de cambios posteriores pueden contener un perfil reducido: no los confundas con el original del paquete.

## Verificación

```powershell
python -m unittest discover -s mods/chunithm-performance/tests -v
```

La tabla local tiene 19 registros con dos strings UTF-8 de longitud prefijada y 14 enteros de 32 bits. El catálogo Acroarts tiene 64 registros con tres strings y dos enteros. El lector exige consumo completo, rechaza truncamientos e IDs duplicados y conserva los bytes ajenos a los campos seleccionados. Con todas las familias habilitadas, `reduced` cambia 81 referencias y `off` cambia 102; la tabla sigue midiendo 1572 bytes.

La prueba jugable queda a cargo del usuario, en **Buriki no Dance / Master**, como solicitó. Comprobar tap, hold, slide, flick, air y sus juicios; volver a `original` si faltan señales o aparece cualquier anomalía. Las pruebas de archivos no demuestran que la ruta se ejecute durante un tramo ni un aumento de rendimiento.
