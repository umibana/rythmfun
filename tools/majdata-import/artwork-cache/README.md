# Caché de portadas majdata

`build.ps1` compila `PrepareArtwork.exe` con el compilador .NET Framework de Windows. `test.ps1` comprueba la generación inicial, la reutilización, los cambios de origen y la recuperación de derivados ausentes o dañados.

Uso:

```powershell
.\PrepareArtwork.exe --package 'C:\ruta\del\juego\Package'
```

Lee las portadas originales de `options/C001/AssetBundleImages/jacket` y conserva sus originales. Genera portadas JPEG de 512×512 y miniaturas de 128×128 bajo `majdata-cache/artwork/<ID>/`, junto con `manifest.xml`. Conserva la proporción y añade márgenes cuando sea necesario.

En cada lanzamiento compara nombre, tamaño y fecha del original, valida las dimensiones de los derivados y reutiliza los pares válidos. Si cambió la metadata, compara SHA256 antes de regenerar. Sólo convierte imágenes nuevas, modificadas o con derivados ausentes/dañados. Una imagen inválida produce un error y conserva los derivados anteriores disponibles. Si se retiró un original, su ID sale del manifiesto para permitir la carga habitual del juego. La comprobación y el manifiesto se actualizan en cada lanzamiento, sin volver a convertir todo el catálogo.

Una sustitución que conserve simultáneamente nombre, tamaño exacto y fecha no se detecta por esta comprobación rápida: modifica la fecha o retira sus derivados para forzar la actualización.

El `start.bat` del juego ejecuta esta herramienta antes de Sinmai. `CustomArtworkCache.dll` lee el manifiesto y carga perezosamente las imágenes preparadas; conserva las texturas decodificadas durante la sesión para reutilizarlas al reconstruir la selección. Las imágenes nativas y los fallos continúan por la ruta habitual del juego/AquaMai.

Para regenerar un par, retira sus derivados con el juego cerrado y vuelve a lanzar. Para reconstruir todo, aparta la carpeta `majdata-cache/artwork`. Los ZIP y las portadas originales no se modifican.
