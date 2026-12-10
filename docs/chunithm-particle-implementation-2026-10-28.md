# Primer prototipo de reducción selectiva

Plan de origen: [estabilidad de 120 FPS](plan-estabilidad-120fps-chunithm.md). El usuario confirmó **Master** y asumirá la comparación jugable. No se cambió dificultad/chart ni se ejecutaron comparaciones automáticamente.

## Ruta identificada

La inspección local encontró una alternativa a intervenir globalmente `ParticleShape`: las tablas de notas referencian recursos de Acroarts por ID. El formato completo de las tres tablas se decodifica sin bytes residuales:

| Tabla | Registros | Estructura por registro |
| --- | ---: | --- |
| NotesEffect | 19 | ID, 2 strings UTF-8 prefijados con longitud, 14 uint32 |
| NotesCharaEffect | 8 | ID, 2 strings, 7 uint32 |
| Acroarts | 64 | ID, 3 strings, 2 uint32 |

IDs relevantes: 0 = NONE (ruta vacía); 23 = EF_Tap_bomb; 24 = EF_Tap_reaction; 25 = EF_Tap_text; 26 = EF_AirAction_text; 27 = EF_Flick_bomb; 28 = EF_Flick_reaction; 29–35 = variantes de EF_Air_Bomb; 36–42 = variantes de EF_AirDown_Bomb; 44 = EF_Slide_Keep. Las referencias a 24/25/26/28/44 se conservan. Los nombres y las referencias del catálogo identifican los recursos; el efecto visual y la ruta de ejecución no se han verificado dinámicamente.

El prototipo cambia exclusivamente referencias a 23/27, y opcionalmente 29–42, dentro de las primeras once columnas de NotesEffect. Mine se conserva íntegro por posible feedback de daño. El ID 0 ya aparece en esas columnas del archivo original, incluso en todas las primeras once del registro Chara. Esto sustenta usar NONE como candidato experimental, pero no demuestra el contrato de todas las ramas nativas que consumirán la tabla. No se han eliminado recursos, reemplazado texturas ni cambiado tablas de notas/juicios para forzar coincidencias.

## Pistas nativas que se descartaron como parche

En el ejecutable local de SHA256 `bf5f17754a191210deb52e685ee9c2246ee907010a9fec436ca4b6b76eef9800`, con base preferida 0x400000:

- `MaxParticleNum` está en VA 0x1819824. La instrucción `push` de VA 0x627c0c pasa esa clave a una lectura de entero en 0x627c15; el resultado se escribe en `[ebx+0x1c]` en 0x627c1d. Está en una secuencia de lectura de parámetros de partículas. No constituye una opción INI global ni un hook selectivo de notas demostrado.
- Las referencias a `NotesEffectTableRecord` (0x19a02dc) y `NotesCharaEffectTableRecord` (0x19a0318) aparecen en inicialización/registro de tablas (0x5289c2 y 0x528a62). No son funciones de emisión de partículas.
- Las clases de partículas incluyen varios motores/clases: ParticleShape, SglBasicParticle, SglParticle2 y Sgl2DParticle. Suprimir una de ellas globalmente no ofrece aislamiento suficiente.

Estas direcciones documentan la inspección; el prototipo no las utiliza.

## Decisiones y límites

- Se trabaja en un nuevo directorio `mods/chunithm-performance`, sin alterar los numerosos cambios previos de RythmFun ni el código fuente del mod instalado.
- Se implementó un mod de datos en vez de otra DLL: evita inventar ABI/hooks y permite restaurar el archivo exacto. El coste de una interpretación incorrecta del catálogo es una regresión visual o un fallo al cargar; por eso se identifica como experimental y se conserva el original.
- `reduced` significa retirar solo los estallidos comunes; no reducir a la mitad una emisión cuya estructura no se ha validado. `off` amplía el mismo conjunto a los estallidos de air. Los recursos ambiguos de finalización AirBounce/AirLadder permanecen.
- Aún no se confirma por trazas que NONE evite todo el trabajo de creación/simulación, ni que las partículas expliquen el bajón. La comparación y la inspección visual siguen pendientes.
- A petición posterior del usuario se añadió INI persistente, interruptor general y toggles por familia. Un bloque reversible en `launch.bat` aplica las preferencias antes del daemon/juego; no hay cambios en caliente.
- El revisor independiente no pudo ejecutarse por límite de uso del servicio. Se realizó revisión manual, con pruebas de instalación/restauración, configuración inválida, juego activo, fallo de escritura y conservación de los campos protegidos. Esto no equivale a revisión independiente ni validación de las ramas nativas en partida.

## Otras oportunidades, pendientes de autorización para implementar

La captura previa muestra presentación `Composed: Copy with GPU GDI` y una espera apreciable dentro de Present. Probar una ruta de pantalla completa compatible es una oportunidad independiente; debe confirmarse con PresentMon y mantener las demás variables constantes. No se cambió el modo de presentación.

El mod existente realiza incrementos atómicos de contadores por llamada a efectos y usa un lock en cada Present cuando la medición está habilitada. El INI permite desactivar la medición, pero no todos los contadores de efectos. Una variante con telemetría opcional podría evitar trabajo de diagnóstico; no se ha medido su impacto y no se modificó esa DLL en esta implementación.

## Instalación y verificación del 29 de octubre

Instalado con `enabled=1`, `mode=reduced` y las tres familias habilitadas. `air` permanece visualmente original en este modo. `bin/launch.bat` solo recibió el bloque propio previo al daemon; al retirarlo, su hash coincide exactamente con el lanzador anterior (`e1c0ba830733817e2c558864aecd714afc466144dc036ad3742e5c8e04e0160e`). Backup del lanzador en `chuni-performance-backups/particles-install-20261029T172815Z-18e9562a/`.

Verificación ejecutada:

- 28 pruebas de política, parser, INI, instalación y restauración correctas; sintaxis PowerShell correcta.
- Ejecución del helper instalado, sin abrir el juego: reducido → `enabled=0` → reducido. La desactivación restituyó el SHA256 original exacto de NotesEffect.
- Perfil reducido: 81 referencias cambiadas, SHA256 `75c421f546c37a8229bc31ac28c5b53eacd9d47c635a12b91f726ead05ced720`; texto/reacción/continuidad (columnas 11–13), strings y registro Mine comprobados contra el original.
- Hashes de ejecutable, DLL/INI de bloom, segatools, chusanwide, Acroarts y NotesCharaEffect conservados.
- Una segunda aplicación sin cambios resultó idempotente, sin crear otro backup.

No se inició el juego ni se hizo comparación de FPS. La apariencia, tolerancia del motor a NONE en cada ruta y mejora de rendimiento siguen pendientes de la prueba del usuario. El estado instalado es experimental, no una configuración validada en partida.
