# Conexiones a máquinas (investigación F5)

Fuentes: documentación online del sector (fabricantes de máquinas y software de bordado). Resumen verificado 11/2026.

## Métodos de conexión de referencia

| Método | Enlace | Uso típico |
| --- | --- | --- |
| **Stitch Manager** | Serie COM directa | Máquinas antiguas (Tajima, Barudan) con cable serie; envía sin cambiar de formato |
| **Machine Manager** | Red (fábrica) | Descarga centralizada, cola de trabajos, estado de máquinas |
| **Connection Manager** | USB / carpeta / LAN | Janome MB-4, Barudan LEM (carpetas vigiladas), software propietario |
| **EmbroideryHub** | LAN/Wi-Fi | Brother PR680W/PR1055X/PR1060X, Happy (2021+) |
| **EmbroideryConnect** | Wi-Fi → USB | Cualquier máquina USB; "push"/"pull" vía red |
| **Hardware Setup (Legacy)** | COM/LPT | Configuración de conexiones directas: nombre, puerto, protocolo |

## Ajustes serie (Standard Serial)

- Puerto: COM1/COM2 · Baudios: **9600 o 38400** · Datos: 8 · Parada: 1
- Paridad: ninguna · Handshake: **Hardware** (Tajima) / "Embroidery Machine" (Barudan)
- Cables: Type Q (25-25), Type R (9-25 pin máquina)
- Casilla **Auto Download**: envía sin confirmación previa
- Formatos por máquina: Tajima → DST/TBF/T01 · Barudan → U??/U03/T03/DSB

## Implementación en EmbroideryCraft (`src/machine.rs`)

- `MachineConnection { name, kind, format, auto_download }` — equivalente a una
  entrada de Hardware Setup.
- `LinkKind`:
  - `Serial { port, baud }` → `serialport` (8N1, handshake hardware).
  - `Tcp { host, port }` → `std::net::TcpStream` (estilo EmbroideryHub).
  - `Folder { path }` → escribe `<BASE8>.<EXT>` en mayúsculas, usando el nombre
    del diseño (estilo Connection Manager). Es el modo de la Caydo: se escribe
    una carpeta y luego se copia al pendrive.
  - `Simulator` → verifica el flujo sin hardware (cuenta bytes).
- Envío: `Archivo > Enviar a máquina (Stitch Manager)...` + botón de enviar en la
  barra; convierte el diseño actual al formato de la conexión
  (`formats::write_any`) y lo transmite en un hilo aparte. El diálogo muestra
  barra de progreso, tiempo y botón Cancelar; al terminar deja el resultado en el
  mensaje de estado.
- Cola multi-máquina: «Añadir a la cola» codifica el diseño y lo deja esperando
  para la conexión elegida; «Iniciar cola» envía los pendientes en orden (uno
  cada vez) y continúa tras un error. Cada ítem muestra su estado (En cola,
  Enviando, Hecho, Error, Cancelado); Cancelar detiene la cola y «Vaciar
  terminados» limpia el historial. Hardware Setup muestra «Enviando» o el número
  de pendientes por conexión.
- Configuración: `Configuración > Hardware Setup...` — lista de conexiones con
  alta/baja y detección de puertos COM disponibles.
- Pendiente: protocolos reales por marca (handshake/ACK) y formatos específicos
  para Barudan; requieren marca y modelo exactos.

## Caydo CE01 (pendrive)

La CE01 no tiene conexión por cable ni por red: solo lee los diseños de un
pendrive USB. En la app se trata como una conexión de tipo **carpeta**, con
estas pautas:

- USB en **FAT32** y el archivo en la raíz (o en una sola carpeta).
- Formatos: **PES** (conserva los colores), **DST** (universal, sin color) y
  **EXP** (sin color). El preset de la conexión usa PES y permite cambiarlo.
- Nombres **8.3**: base ASCII de hasta 8 caracteres, en mayúsculas, y extensión
  en mayúsculas (`BORDADO1.PES`). Los acentos, espacios y signos se eliminan.
  Si dos diseños comparten los 8 primeros caracteres, el segundo sobrescribe al
  primero en la carpeta.
- Campos: **4×4" = 100×100 mm** y **4×9.25" = 100×235 mm**. La app avisa si el
  diseño no cabe ni girado 90°.
- `Archivo > Exportar para Caydo (PES + DST + EXP)...` escribe los tres archivos
  de una vez para que se pueda probar en la máquina cuál reproduce mejor el
  color; la exportación normal escribe solo el formato de la conexión.
- Orientación: los tres formatos se generan con la misma orientación física
  (DST/EXP guardan Y hacia arriba; PES/PEC hacia abajo), verificada con las
  tablas de bytes de pyembroidery. Aun así, conviene coser una prueba pequeña
  antes de un trabajo largo.
- No hay envío directo desde la app a la máquina: el flujo es exportar a una
  carpeta, copiarla al pendrive (FAT32) y conectarlo a la CE01.
