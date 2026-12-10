# RythmFun Magical Performance

Mod independiente para **maimai Magical + Omnimix**, con MelonLoader 0.6.4 net35 y Unity 2018.4.7f1. No necesita modificar AquaMai ni los ensamblados del juego.

## Uso

Pulsa **F8** para abrir/cerrar el panel. Cada botón alterna **Original → Reducido → Apagado**. Los cambios se guardan automáticamente; durante una canción se aplican al salir de ella. Conviene ajustar las opciones en selección.

| Opción | Qué controla |
| --- | --- |
| Fuegos artificiales centrales | Partículas decorativas de TapCEffect |
| Tap / EX | Destellos de acierto, separados por tipo |
| Hold / Liberación de hold | Partículas sostenidas y su remate, por separado |
| Break | Partículas de acierto de break |
| Touch / Destello central | Partículas de touch y del centro, por separado |
| Evitar trabajo en efectos inactivos | Omite el recorrido de partículas de un controlador decorativo cuya raíz ya está apagada |

**Reducido** usa la mitad de emisión por tiempo, distancia y ráfagas, y la mitad del límite de partículas (mínimo uno si el límite original era positivo). No reduce la resolución de las texturas. **Apagado** detiene y limpia las partículas de esa familia y evita ejecutar su reproducción; no se limita a hacerlas invisibles.

Los valores iniciales conservan todos los efectos en Original y activan únicamente la optimización de efectos inactivos. Para empezar, prueba apagar los fuegos artificiales y reducir EX y break. El interruptor general vuelve al comportamiento nativo y conserva tus preferencias para reactivarlas. “Restaurar originales” restablece los efectos y deja activada la optimización de inactivos; esta última tiene su propio interruptor.

Se conservan la resolución **2160×3840**, escala, frecuencia, VSync, límite de FPS, calidad global, vídeo de fondo, notas, trazas, juicios, audio y entrada. No hay contador de FPS, registro de tiempos ni telemetría.

Configuración: `Package/UserData/RythmFun.MagicalPerformance.ini`. Con el juego cerrado puedes editar `Original`, `Reduced` u `Off` por familia; valores desconocidos se ignoran. `Enabled=false` desactiva todos los ajustes. El panel muestra errores de guardado y no cambia la configuración activa si falla la escritura.

## Compilar e instalar

Con el juego cerrado, desde PowerShell:

```powershell
.\build.ps1 -GamePackage 'C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package'
.\install.ps1 -GamePackage 'C:\Users\Lost\Documents\Games\MAIMAI MAGICAL + OMNIMIX\Package'
```

El instalador compila, ejecuta pruebas y comprueba las firmas de la instalación real antes de copiar `RythmFun.MagicalPerformance.dll` a `Mods`. Conserva el INI existente y guarda cualquier DLL anterior en `Package/Modding-backups/magical-performance-<fecha>`, con un registro de hashes. No cambia otros mods, configuraciones ni scripts de arranque.

Para retirarlo, cierra el juego y aparta únicamente `Package/Mods/RythmFun.MagicalPerformance.dll`. El INI puede conservarse para una reinstalación.

## Implementación y verificación

Los parches se limitan a controladores decorativos registrados desde `Monitor.TouchEffect.SetUpParticle` y `Monitor.TapCEffect.SetUpParticle`. Las partículas se buscan una vez al crear cada efecto. Los valores originales y las ráfagas se guardan para restaurar ajustes sin reducirlos acumulativamente. No se recorren escenas por frame ni se crean arrays en el callback por acierto. Los objetos destruidos se retiran del registro al crear lotes, cambiar de escena o aplicar ajustes.

El modo apagado mantiene el contrato nativo `IsStop()` para que los monitores puedan liberar y reutilizar efectos. El modo Original no reemplaza la reproducción nativa. La optimización de inactivos evita exclusivamente una comprobación sin cambios visibles: el `Update` original recorre `isPlaying` y vuelve a apagar una raíz que ya estaba apagada.

Las pruebas cubren configuración, familias, interruptor general, cambios pendientes y restauración de límites/emisión. Cecil verifica firmas reales, el contrato de pooling y las operaciones del `Update` que se optimiza. La compilación valida las APIs de partículas de Unity 2018. No sustituye una prueba visual en partida ni permite afirmar un aumento específico de rendimiento.

Verificación del 25/10/2026: 50 comprobaciones de política correctas; comprobación de firmas/IL y compilación correctas. Revisión independiente sin defectos importantes identificados. En el arranque real de las 12:36:47 (Chile), MelonLoader confirmó `Magical Performance ready`; no hubo errores del mod en ese arranque y la sesión se cerró normalmente. Esto verifica la aplicación de los parches, pero todavía no la apariencia del panel ni el comportamiento visual en una partida.

No se desactivan `FX_MotionEffects` ni `FX_ScreenPosWave`: también pueden intervenir en animaciones y materiales de la interfaz y no hay aislamiento suficiente por recurso para incluirlos aquí.

Fuente consultada para comparar HideHanabi: [AquaMai, commit instalado 4732cda](https://github.com/MuNET-OSS/AquaMai/blob/4732cda/AquaMai.Mods/Fancy/GamePlay/HideHanabi.cs). Ese mod sólo cambia el tamaño visible de las partículas; esta implementación detiene su reproducción cuando la familia está apagada.
