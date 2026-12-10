# Mod independiente de efectos para maimai Magical

## Objetivo y límites

Reducir el coste de efectos visuales durante las canciones. El usuario excluyó toda medición y contador de FPS. El usuario eligió un mod independiente y quiere conservar la resolución actual. No se modifican resolución, escalado, frecuencia de pantalla, VSync, límite de FPS, texturas generales, audio, entrada, notas ni juicios.

## Enfoques

- Configurar AquaMai: menor trabajo, pero controles limitados; su HideHanabi sólo establece maxParticleSize=0 en los renderers y no detiene explícitamente la simulación.
- Mod independiente con Harmony y MelonLoader: elegido por el usuario; permite controles por familia y medidas comparables. Requiere comprobar el ciclo de vida de efectos y compatibilidad con los mods instalados.
- Reducir resolución: descartado por preferencia del usuario.

## Evidencia de la instalación

Magical utiliza Unity 2018.4.7f1, MelonLoader 0.6.4 net35 y AquaMai 1.9.11-g4732cda. El arranque solicita 2160×3840. AntiLag está activo. Las cachés CustomArtworkCache y CustomOptionFolders ya están instaladas. No hay una captura de tiempos por frame que atribuya las caídas a partículas: son un candidato por evaluar, no una causa confirmada.

La inspección de Assembly-CSharp.dll confirma TapCEffect.SetUpParticle/Execute/Stop/IsStop y TouchEffect.SetUpParticle/PlayParticles/Execute/StopAll. TouchEffect asigna índices distintos: touch 0, tap 1, hold 2, liberación de hold 3, EX 4, break 5, centro 6. Los prefabs están separados en GameParticleContainer. La implementación debe conservar estados, limpieza y reutilización de objetos aunque omita una reproducción visual.

## Diseño propuesto para aprobación

- DLL propia en Mods, fuentes y compilación reproducible en mods/magical-performance del repositorio. Configuración propia, sin editar AquaMai.toml ni Assembly-CSharp.dll.
- Panel compacto en español, propuesto con F8, con interruptor general y niveles Original / Reducido / Apagado por familia: fuegos artificiales centrales, tap/EX, hold/liberación, break y touch/centro. Sólo se incluyen partículas decorativas; las notas, trazas y juicios se conservan.
- Reducido limita emisión y cantidad máxima de partículas únicamente en instancias de esas familias. Los valores originales se guardan para restaurarlos sin acumular reducciones. Apagado evita reproducción/simulación donde el ciclo de vida lo permita; no se limita a ocultar el renderer.
- Valores iniciales: efectos originales y optimización de efectos inactivos activada. El usuario puede comparar y elegir, sin atribuir a estos cambios beneficios todavía no medidos.
- Cambios persistentes desde el panel; se aplican en selección o en la próxima canción cuando una transición en vivo pueda dejar un efecto incompleto. El panel indica si un cambio está pendiente. Tecla y archivo de configuración se documentan.
- Optimización opcional de CPU: omitir FX_Controler.Update sólo para controladores decorativos registrados cuya raíz ya está inactiva. Sin telemetría ni búsquedas globales por nota.
- Retirada reversible: cerrar el juego y retirar la DLL. Se conserva copia de cualquier archivo reemplazado al instalar.

## Validación

Probar configuración inválida, selección de familias, restauración sin reducción acumulativa y límites de partículas. Verificar firmas y rutas reales del juego con Cecil, compilar contra las DLL instaladas y revisar compatibilidad con HarmonyX. Comprobar inicio y ausencia de errores si se puede ejecutar el juego. La mejora de FPS sólo se afirmará tras comparar la misma canción y tramo, con la misma resolución; una compilación correcta no demuestra mejora de rendimiento.

## Pendiente

Diseño aprobado por el usuario con la eliminación de toda medición de FPS y solicitud de revisar otras optimizaciones. F8 y los niveles se conservan del diseño aceptado.
