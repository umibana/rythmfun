# Control desde el teléfono

Diseño aprobado en la conversación: una página local convierte el teléfono en touchpad y teclado del gabinete, mirando la pantalla del PC. No transmite vídeo.

Acceso desde Settings → Sistema, activación manual, QR y enlace para cada dirección IPv4 local. El teléfono y el PC usan la misma red. Código de sesión aleatorio incluido en el QR, renovado al desactivar/reactivar. El servidor permanece activo durante el juego y se cierra con el launcher. No queda habilitado al reiniciar.

Touchpad con desplazamiento relativo, toque para clic izquierdo y gesto de dos dedos para rueda. Botones para clic izquierdo/derecho, Enter, Escape, retroceso y flechas. Campo de texto con envío explícito, sin robar foco al juego.

Alternativas: controlar Windows desde el launcher (elegida por servir en varios juegos), integrar exclusivamente la API de Spice (más específica), transmitir la subpantalla (aplazada por complejidad y porque el usuario ve el gabinete).

Decisiones de implementación: HTTP/WebSocket en red local, una conexión de control a la vez, autenticación antes de aceptar entradas, comprobación de origen, mensajes y texto acotados, eventos completos sin teclas mantenidas. Windows SendInput requiere que el launcher tenga nivel de permisos suficiente para el juego. La compatibilidad real con Sound Voltex la comprobará el usuario.
