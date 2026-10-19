# Integración de cuenta maimai DX NET

Flujo aprobado: Opciones del juego → Cuenta de maimai → ventana propia de
RythmFun con sesión de NET → extraer → revisar → guardar JSON para AquaDX.
La conversión reutiliza las reglas verificadas en la herramienta independiente.

## Contrato

- Leer el catálogo y los IDs de personajes/cosméticos de la instalación elegida.
- Inicio de sesión normal en un WebView separado con almacenamiento propio.
- La página remota solo puede entregar una captura a una sesión de extracción
  activa. No puede abrir archivos, guardar, lanzar juegos ni acceder a tarjetas.
- El launcher recoge la captura en memoria y convierte dentro de su interfaz local.
- Scores: JSON incremental; no necesita una exportación personal como plantilla.
- Perfil completo: requiere exportación de base de la misma cuenta y conserva
  campos desconocidos. Añade perfil, inventario y últimas partidas verificadas.
- Mostrar totales, canciones sin correspondencia e historial parcial antes de guardar.
- Guardar JSON e informe con diálogo local; no subir automáticamente a AquaDX.
- No incluir capturas privadas, catálogos de esta instalación ni IDs de esta cuenta
  en los recursos publicados del launcher.

## Implementación y comprobación

- [x] Compartir los conversores de perfil/historial entre Node y el navegador.
- [x] Añadir lector de NET reutilizable con cancelación, progreso y validación de sesión.
- [x] Añadir comandos nativos para catálogo, ventana, entrega limitada y guardado local.
- [x] Integrar el panel en Opciones y revisar los resultados antes de exportar.
- [x] Probar conversión, captura, ACL, catálogo y conservación de datos.
- [x] Compilar interfaz y aplicación; revisión final.
- [ ] Comprobación interactiva de los paneles en el launcher: pendiente de desbloquear Windows.

Se trabaja sobre el estado actual del proyecto, que ya contiene cambios de otras
funciones y las herramientas independientes sin confirmar. Se conservan esos cambios.

## Evidencia

- 37 pruebas Node correctas: `node --test tools/maimai-export/*.test.mjs tests/platform.test.mjs`.
- 7/7 pruebas DOM en navegador: `browser-net-tests.html`, con páginas HTML de prueba
  descargadas y sin necesidad de renderizarlas ni de acceder a una cuenta.
- La conversión integrada de la captura privada previamente verificada conserva
  rating, inventario, opciones y mejores scores; agrega el historial real disponible.
- El esquema de partida está definido explícitamente, también para bases con
  `userPlaylogList` vacío. Campos no observados permanecen neutros.
- La compilación final y la puesta al día del ejecutable se coordinan con el chat
  «Preparar mods para SDEZ 1.66», autorizado por el usuario para cerrar el conjunto.
- Las capturas reales y los resultados personales siguen en `generated/`, ignorado.

## Verificación conjunta del launcher — 19/10/2026

- 36 pruebas nativas correctas con `tools/test-native.ps1`; incluye el bloqueo
  entre importación/juego, instancia única, rutas de importación y exclusión de
  charts custom del catálogo de NET. La ejecución usa un manifiesto de Common
  Controls v6 para el programa de pruebas de Tauri en Windows.
- 37 pruebas JavaScript correctas; 15 del importador Python y 16 comprobaciones
  del preparador de imágenes. Las 18 pruebas de la interfaz Rust también pasaron.
- Trunk release, aplicación nativa release con `custom-protocol` y compilación
  nativa de desarrollo correctas. MinGW evita exportar automáticamente símbolos
  internos de la biblioteca auxiliar para no superar el límite de exportaciones PE.
- El ejecutable del Escritorio se actualizó con los recursos embebidos y el
  cargador WebView2. El anterior se conserva en `%LOCALAPPDATA%/RythmFun/backups/20261019-before-maimai`.
- El proceso inicia y la accesibilidad expone Home, Settings y ambas entradas de
  juegos. Windows estaba bloqueado, por lo que no se interactuó con los paneles
  ni con el inicio de sesión. La sesión autenticada de NET debe iniciarla el usuario.
- Los lectores de NET excluyen `options/C001` y género 100/majdata, además de Utage,
  para no asociar scores oficiales a IDs de charts custom con el mismo título.
