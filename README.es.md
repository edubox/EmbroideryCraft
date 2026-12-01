# EmbroideryCraft

[English](README.md) · **Español**

**Editor y visor de bordados open source**, escrito en Rust con
[egui](https://github.com/emilk/egui).

[![Licencia: GPL v3 o posterior](https://img.shields.io/badge/licencia-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

EmbroideryCraft es una aplicación de escritorio para **digitalizar, editar y
visualizar diseños de bordado**. Trabaja en milímetros con el eje Y hacia
arriba, compila objetos editables a puntadas reales y exporta a los formatos
que usan las máquinas de bordar domésticas e industriales.

![Pantalla de inicio de EmbroideryCraft](docs/screenshots/comienzo.png)

## Características

### Digitalización

- Puntada **corrida**, **triple** y **bean** (ida-vuelta-ida).
- **Satén** de línea y columnas satén con entradas **A, B y C** (bordes
  suavizados y subcapa central).
- **Relleno** por barrido con ángulo y densidad configurables.
- Formas cerradas: polígono, círculo, elipse, rectángulo, diamante, hexágono y
  arco de tres clics.
- **Lettering con fuentes TTF/OTF reales**: acentos, ñ, minúsculas, cifras y
  varias líneas. Incluye tres fuentes libres (Noto Sans, Noto Sans Bold y Noto
  Serif) y usa también las **tipografías instaladas en el sistema**, con buscador
  en el selector y carga bajo demanda. La ventana **Letras refinadas** ajusta
  fuente, altura, entreletra, línea base y letra satén en bloque, y permite añadir
  pares de **kerning manual** en mm.
- **Digitalización automática** de PNG/JPG/WebP con recorte de fondo y
  **foto-bordado**: retratos de 2–8 colores (o grises) con densidad variable,
  más densos en las sombras y más abiertos en las luces.
- **Rellenos especiales**: **aplique**, **punto de cruz** y **encaje FSL**
  (hilo libre) sustituyen al relleno normal sin perder la geometría editable,
  con intensidad ajustable.
- **Importación vectorial** de **SVG**, **EPS** y **AI clásico**: cada forma se
  convierte en un relleno o una corrida editable, con agujeros por anidamiento y
  el hilo más cercano de la paleta.
- **Tutorial completo** en [`docs/tutorial.md`](docs/tutorial.md) y
  [`docs/tutorial.pdf`](docs/tutorial.pdf), y **manual de usuario** con capturas
  y figuras de cada grupo de herramientas en
  [`docs/manual/manual.md`](docs/manual/manual.md) /
  [`docs/manual/manual.pdf`](docs/manual/manual.pdf) (español) y
  [`docs/manual/manual.en.md`](docs/manual/manual.en.md) /
  [`docs/manual/manual-en.pdf`](docs/manual/manual-en.pdf) (inglés).
- **Reforma**: arrastra puntos de control, doble clic en un tramo para insertar
  un punto y clic derecho sobre un punto para borrarlo.
- **Selección libre, polígono y polilínea**, formas a mano alzada, ángulo de
  puntada y capas de visualización de nodos/ángulos/entrada-salida.
- Catálogo completo de herramientas y su estado en
  [`docs/paleta-completa.md`](docs/paleta-completa.md).
- Paletas de **12 motivos de contorno** y **12 motivos de relleno** aplicados al
  compilar las puntadas, con administrador de motivos que aplica a la selección
  o fija el valor de los objetos nuevos.
- **Lentejuelas** simuladas: rellena una forma con una rejilla de discos de
  anillo satén y fijación central, con diámetro, separación y volteo ajustables.
- **Colorways** múltiples con hilos editables para probar combinaciones de color
  sin tocar el diseño.

### Automatización y ayudas

- **Gráficos de referencia**: importa una imagen **PNG, JPG/JPEG o WebP** como
  capa de bitmap bajo el bordado, con opacidad, tamaño y posición ajustables.
- **Diseño inteligente / vectorización**: convierte una imagen PNG, JPG/JPEG o
  WebP en rellenos con sus agujeros y el hilo más cercano de la paleta; área
  mínima, simplificación y umbrales configurables.
- **Telas automáticas** y **bastidor automático** según el tipo de tejido y el
  tamaño real del diseño.
- **Reproductor paso a paso** con porcentaje, posición de la aguja y avance de
  una puntada; al cerrar la ventana se detiene y se ve el diseño completo.
- **Vista 3D (prenda)**: simula el bordado sobre tela plana, camiseta o toalla,
  con giro, zoom, relieve y volumen de hilo.
- **Dividir en varios bastidores**: reparte el diseño en piezas que caben en la
  máquina, con solape, patrón de nombres, vista previa y exportación por pieza.
- **Conversión por lotes**: convierte muchos archivos a la vez, con carpeta de
  salida, formato, nombres automáticos y división opcional por bastidor.
- **Grupos de barras de herramientas** para guardar espacios de trabajo
  (Digitalizar, Editar, Lettering, Todo o los tuyos).

### Edición y visor

- Lienzo en milímetros con cuadrícula, reglas, retícula de origen, zoom con la
  rueda y desplazamiento.
- Selección simple y por marco, mover, escalar, girar 90°, inclinar y espejar.
- Deshacer/rehacer (100 pasos), cortar, copiar, pegar, seleccionar todo y borrar.
- Cinta contextual con las opciones de la herramienta activa y docker de
  propiedades del objeto. Las barras se adaptan: si un control no cabe a lo
  ancho, baja a una nueva fila en lugar de perderse.
- Barra de estado con ayuda contextual de cada herramienta y **posición del
  puntero** en mm sobre el lienzo.
- Al dibujar, **Shift** ajusta a pasos de 1 mm y **Ctrl** a pasos de 10 mm; las
  formas muestran una etiqueta con su tamaño mientras se crean.
- Tema claro u oscuro (`Ventana → Tema`); el lienzo conserva el color de tela.
- **Interfaz en español e inglés** (también los avisos, el instalador y el
  desinstalador), a elegir en `Ventana → Idioma`. Los idiomas nuevos se añaden
  con un único archivo `.lang` en `locales/`, sin tocar Rust.
- TrueView opcional: hilo grueso con sombra desplazada y brillo.

### Formatos

| Formato | Leer | Escribir |
|---|---|---|
| DST (Tajima) | ✅ | ✅ |
| EXP (Melco) | ✅ | ✅ |
| PES / PEC (Brother) | ✅ | ✅ |
| JEF (Janome) | ✅ | ✅ |
| VP3 (Pfaff) | ✅ | ✅ |
| XXX (Singer) | ✅ | ✅ |
| HUS (Husqvarna) | ✅ | — |
| SEW (Janome) | ✅ | ✅ |
| PCS / PCQ / PCD (Pfaff) | ✅ | ✅ |
| U01 (Barudan) | ✅ | ✅ |
| JPX (Janome) | ✅ | — |
| SHV (Husqvarna Viking) | ✅ | — |
| EMB | solo vista previa | - |

Los formatos se contrastan con las especificaciones abiertas de la comunidad
(por ejemplo, [pyembroidery](https://github.com/EmbroidePy/pyembroidery), MIT).

**EMB** es un contenedor de digitalización por objetos: guarda satén, relleno,
lettering, etc. y el programa que lo creó genera las puntadas al abrirlo, así
que no se puede convertir a DST sin reimplementar su modelo de objetos.
EmbroideryCraft extrae su **vista previa** (`TRUEVIEW_ICON`) y la ofrece en
*Importar gráfico* y *Digitalización automática* como imagen para trazar encima.
El formato de trabajo por defecto es **DST**.

### Conexión a máquinas

- Envío por **puerto serie** (8N1, handshake hardware, 9600/38400 baudios).
- Envío por **TCP/LAN**.
- **Carpeta de salida para pendrive** (deja el diseño en una carpeta lista para
  copiar a la memoria USB; la Caydo CE01 no tiene conexión por cable).
- **Exportación para pendrive**: `Archivo → Exportar para Caydo (PES + DST + EXP)`
  genera los tres formatos a la vez con nombres FAT 8.3 en mayúsculas, para que la
  CE01 elija el que mejor conserve los colores (PES) o el más universal (DST).
  Después se copia la carpeta al pendrive y se conecta a la máquina.
- **Simulador** para probar el flujo sin hardware.
- El envío corre en segundo plano con barra de progreso, tiempo transcurrido y
  botón Cancelar; se usa el formato configurado en cada conexión.
- **Cola multi-máquina**: encola el diseño para una conexión y la cola envía los
  pendientes en orden, con estado por trabajo (En cola, Enviando, Hecho, Error,
  Cancelado) y cancelación de toda la cola.
- Configuración de conexiones en `Configuración → Hardware Setup`.

## Ejemplo de lettering

![Ejemplo de lettering con acentos y ñ](docs/lettering-preview.png)

## Descargas

Las versiones listas para probar se publican en
[**Releases**](https://github.com/edubox/EmbroideryCraft/releases):

- **Windows x64**: `EmbroideryCraft-<versión>-win64.zip` — extrae el ZIP y
  ejecuta `Instalar EmbroideryCraft.exe`; incluye el desinstalador gráfico y
  las DLLs de runtime.
- **Linux x86_64**: `EmbroideryCraft-<versión>-linux-x86_64.tar.gz` — binario,
  lanzador `.desktop` e `instalar.sh` / `desinstalar.sh` para `~/.local`.

## Requisitos

Probado en **Windows 10/11** con la toolchain
`stable-x86_64-pc-windows-gnu`. Para compilar hacen falta:

- [Rust](https://rustup.rs/) estable.
- **WinLibs MinGW-w64** con `dlltool` (el de rustup puede fallar con
  `raw-dylib`).
- Opcional: **Mesa llvmpipe** si trabajas en una máquina virtual sin GPU
  compatible. Las DLLs (`opengl32.dll`, `libEGL.dll`, `libGLESv2.dll`,
  `libgallium_wgl.dll`, …) deben copiarse junto al ejecutable.

En **Linux x86_64** hace falta Rust estable y las dependencias de desarrollo de
X11/Wayland, OpenGL y udev. En Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxinerama-dev \
  libgl1-mesa-dev libegl1-mesa-dev libudev-dev
```

La aplicación usa wgpu, así que necesita drivers Vulkan u OpenGL. En máquinas
virtuales sin GPU, `mesa-vulkan-drivers` (lavapipe) suele bastar.

## Compilar y ejecutar

```powershell
$mingwbin = "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
$env:PATH = "$mingwbin;$env:USERPROFILE\.cargo\bin;$env:PATH"

cargo run --release
```

El binario queda en `target\release\embroiderycraft.exe`.

Tests:

```powershell
cargo test --release
```

Genera además una vista previa de las puntadas de lettering (test ignorado):

```powershell
cargo test --release preview_lettering -- --ignored
```

Paquete portable para Windows x64 (exe + DLLs de runtime + licencias + docs):

```powershell
.\scripts\empaquetar.ps1
```

El ZIP queda en `dist\EmbroideryCraft-<versión>-win64.zip`. Usa `-NoBuild`
para reutilizar los binarios ya compilados y `-WithMesa` si lo vas a ejecutar
en una máquina virtual sin GPU compatible (incluye llvmpipe). El ZIP incluye
`Instalar EmbroideryCraft.exe`, `Desinstalar EmbroideryCraft.exe` y
`version.txt`; los scripts `scripts/instalar.ps1` / `scripts/desinstalar.ps1`
siguen en el repositorio para automatizar la instalación desde la línea de
órdenes.

En Linux:

```bash
cargo run --release
./scripts/empaquetar-linux.sh
```

Genera `dist/EmbroideryCraft-<versión>-linux-x86_64.tar.gz` con el binario,
licencias, documentación, icono, lanzador `.desktop` e `instalar.sh` /
`desinstalar.sh` para `~/.local` (sin root).

La CI de GitHub compila y prueba en Windows (`.github/workflows/windows.yml`) y
en Ubuntu 22.04 (`.github/workflows/linux.yml`), publica ambos paquetes como
artefactos y los adjunta a la release al etiquetar `v*`.

Instalación por usuario (sin administrador):

1. Extrae el ZIP completo.
2. Abre `Instalar EmbroideryCraft.exe` con doble clic.
3. El instalador compara la versión del paquete con la que ya tengas y ofrece
   instalar, actualizar o reinstalar. Puedes elegir la carpeta y crear un
   acceso directo en el escritorio.
4. Al terminar puedes abrir EmbroideryCraft directamente desde la misma
   ventana.

Copia los archivos a `%LOCALAPPDATA%\Programs\EmbroideryCraft`, crea el acceso
del menú Inicio y registra la entrada de «Aplicaciones instaladas». Para
automatizar desde el repositorio sigue disponible
`.\scripts\instalar.ps1 -DesktopShortcut`.

Para desinstalar, usa **Configuración → Aplicaciones instaladas** o ejecuta
`Desinstalar EmbroideryCraft.exe` desde la carpeta instalada. El desinstalador
solo borra la instalación registrada: ejecutarlo desde una copia portable no
elimina nada.

## Uso rápido

1. Al arrancar aparece la pantalla **Comienzo**. Pulsa **Nuevo diseño**.
2. Elige una herramienta en la paleta izquierda; la barra de estado explica
   cómo usarla.
3. Haz clic en el lienzo para dibujar. `Enter`, doble clic o clic derecho
   terminan la digitalización.
4. `Archivo → Abrir…` carga un diseño y `Archivo → Guardar como…` lo exporta.
5. `Ayuda → Cargar diseño de ejemplo` abre una flor de prueba.
6. `Configuración → Hardware Setup` configura el envío a la máquina.

Atajos principales: `Ctrl+Z` / `Ctrl+Y` (deshacer/rehacer), `Ctrl+X/C/V`
(cortar/copiar/pegar), `Ctrl+A` (seleccionar todo), `Supr` (borrar), `Esc`
(cancelar).

## Estructura del proyecto

```
src/
├── main.rs       # Aplicación, pantalla de inicio y editor
├── design.rs     # Modelo de diseño y compilador de puntadas
├── formats.rs    # Lectura/escritura de DST, EXP, PES/PEC, JEF, VP3, XXX, HUS, SEW, PCS, U01, SHV, JPX
├── machine.rs    # Conexiones serie/TCP/carpeta/simulador
├── platform.rs   # Abrir archivos/URL e imprimir según el sistema
├── viewer.rs     # Lienzo, herramientas y Reforma
└── bin/
    ├── instalador.rs    # Instalador y actualizador gráfico
    ├── desinstalador.rs # Desinstalador gráfico
    └── comun/           # Lógica Win32 compartida (registro, accesos, copia)
build.rs          # Icono del .exe y metadatos de versión de Windows
assets/
├── brand/        # Iconos, logotipo y splash
└── fonts/        # Fuentes TTF libres para Lettering
docs/             # Notas de formatos, herramientas y máquinas
```

## Estado del proyecto

La versión actual es la **1.1.0**, funcional y cubre el flujo principal de
digitalización, edición y exportación. Está en desarrollo activo:

- Formato de proyecto propio para guardar objetos editables.
- Protocolos específicos por fabricante (serie/TCP genéricos ya disponibles).
- Lettering con trazos satén y más fuentes.
- Firma Authenticode del ejecutable: falta un certificado OV/EV con clave en
  token/HSM, timestamp RFC 3161 e integración de `signtool` en el empaquetado.
- Paquete Linux: tar.gz con instalador por usuario; AppImage y .deb pendientes.
- Versión para tablet Android/iOS: idea a futuro.

## Contribuir

Las issues y pull requests son bienvenidas. Antes de enviar cambios:

```powershell
cargo fmt
cargo test --release
```

Mantén actualizados `README.md`, `README.es.md`, `docs/manual/manual.md` y
`docs/manual/manual.en.md` si cambias el comportamiento visible. Todos los
iconos de la interfaz y de las herramientas están integrados. La referencia de
nombres y acciones está en [`docs/iconos.md`](docs/iconos.md).

## Licencia

EmbroideryCraft se distribuye bajo la **GNU General Public License v3.0 o
posterior**. Consulta [`LICENSE`](LICENSE).

Copyright (C) 2026 edubox.

- Los avisos de las dependencias y de las fuentes incrustadas están en
  [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md).
- La lista completa generada desde `Cargo.lock` está en
  [`THIRD-PARTY-LICENSES.yaml`](THIRD-PARTY-LICENSES.yaml).

La GPL no concede derechos sobre el nombre ni el logotipo del proyecto.

## Créditos

Hecho con [Rust](https://www.rust-lang.org/), [egui](https://github.com/emilk/egui),
[eframe](https://github.com/emilk/egui/tree/master/crates/eframe) y
[wgpu](https://wgpu.rs/). Fuentes: Noto Sans/Serif (OFL), Ubuntu-Light (UFL),
Hack y emoji-icon-font (MIT).
