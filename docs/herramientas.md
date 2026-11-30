# Herramientas de la paleta izquierda — guía y especificación de iconos

Documento doble: (1) qué hace cada herramienta para tutoriales, (2) el estilo
visual para crear los iconos PNG.

## Dónde están los bocetos

- Los bocetos de la interfaz (editor con paleta y flyouts, pantalla Comienzo)
  se conservan **fuera del proyecto**; pedir la ruta al usuario cuando haga
  falta consultarlos.
- En el boceto del editor, la paleta es la **columna estrecha pegada al borde
  izquierdo** del lienzo, con los iconos organizados por grupos (cada grupo
  abre un flyout; en el boceto varios están desplegados, por eso se ven dos
  columnas).

## Cómo probar las herramientas (guion de tutorial)

1. Comienzo → "Nuevo diseño" (o "Nuevo de plantilla..." para ver un diseño de ejemplo).
2. Elegir herramienta en la columna izquierda (el botón activo se resalta azul).
3. La **barra de estado inferior muestra siempre la ayuda de la herramienta activa**.
4. Lienzo: rueda = zoom · botón central arrastrado = pan · clic derecho = finalizar
   digitalización (o recentrar si no hay nada en curso).

---

## Enumeración de botones (para dibujar los iconos)

Formato: `Nuestro botón` — *tamaño PNG*: 32×32 (se rasteriza a 26 px de botón).
Estilo: icono lineal negro sobre gris claro #F0F0F0, con detalles en
**rojo #E81123** para puntadas y **azul #0066B3** para selección/zoom.

### Grupo 1 — Selección y navegación

| # | Etiqueta actual | Aspecto objetivo | Qué hace (tutorial) | Dibujo sugerido para el PNG |
|---|---|---|---|---|
| 1 | ` SEL` (flecha) | **Flecha de cursor negra** inclinada | Selección de objeto: clic = seleccionar ( caja violeta), arrastrar = mover, Supr = borrar, Esc = deseleccionar | Flecha de cursor negra clásica |
| 2 | ` LUPA` | **Lupa con signo +** | Zoom: arrastrar rectángulo = ampliar esa zona; clic = acercar; clic derecho = alejar | Lupa con + rojo |
| 3 | ` PAN` | **Mano abierta / flechas cruzadas** | Desplazar el lienzo arrastrando (en cualquier herramienta: botón central) | Mano abierta o cruz de flechas |

### Grupo 2 — Puntadas (digitalización)

| # | Etiqueta | Aspecto objetivo | Qué hace | Dibujo sugerido |
|---|---|---|---|---|
| 4 | ` W` | **Zigzag rojo** simple ("puntada corrida") | Puntada corrida: clic = puntos del trazo; Enter/doble clic/clic derecho = coser; Backspace = borrar último punto; Esc = cancelar | Línea quebrada roja de 3 picos |
| 5 | ` WWW` | **Doble zigzag rojo** (puntada triple) | Igual pero 3 pasadas (refuerzo) | Dos zigzags rojos paralelos |
| 6 | ` SAT` | **Banda curva con zigzag** (línea satén) | Línea satén: se marca el eje con clics y se cose un zigzag perpendicular de 3 mm de ancho | Curva con zigzag perpendicular |
| 6b | ` FLE` | **Peine de hilos rojos sobre una barra negra** (flecos) | Flecos (faux chenille): clic = línea de anclaje; el satén sale hacia el lado elegido (8 mm, 0,4 mm de densidad) y se fija con una corrida sobre el anclaje. Se corta la bobina por detrás y se ahueca | Barra negra con puntos azules y 5 hilos rojos ondulados hacia un lado |
| 7 | ` EntA` | **Curva con "1"** (Entrada A) | Columna satén de dos bordes: clic alternando puntos borde-A, borde-B, A, B…; Enter = columna | Dos curvas paralelas unidas |
| 8 | ` Rel` | **Círculo rojo con tramado** (relleno complejo) | Relleno: contorno cerrado con clics + Enter → contorno corrido y relleno de líneas horizontales cada 4 mm | Forma cerrada con rayado horizontal |

### Grupo 3 — Formas (crean contorno + relleno)

| # | Etiqueta | Aspecto objetivo | Qué hace | Dibujo sugerido |
|---|---|---|---|---|
| 9 | ` Pol` | **Polígono irregular** | Polígono: clic = vértices; Enter = cerrar | Pentágono con vértices marcados |
| 10 | ` O` | **Círculo con punto central** | Círculo: arrastrar desde el centro al radio | Círculo con cruz de centro |
| 11 | ` Oo` | **Elipse** | Elipse: arrastrar el rectángulo que la contiene | Elipse enmarcada en rectángulo punteado |
| 12 | ` Rec` | **Rectángulo** | Rectángulo: arrastrar esquina opuesta | Rectángulo simple |
| 13 | ` Dia` | **Rombo/diamante** | Diamante: arrastrar | Rombo |
| 14 | ` Hex` | **Hexágono** | Hexágono regular: arrastrar | Hexágono |
| 15 | ` Arc` | **Arco con flechas** | Arco: clic inicio, clic final, mover = curvatura, clic = fijar (3 clics) | Semicurva con punto de control |

### Grupo 4 — Otros

| # | Etiqueta | Aspecto objetivo | Qué hace | Dibujo sugerido |
|---|---|---|---|---|
| 16 | ` A` | **Letra "A"** | Lettering: clic en el lienzo → ventana de texto → borda el texto (A-Z, 0-9) con fuente de puntadas | "A" con puntadas |
| 17 | ` Got` | **Cuentagotas** | Toma el color del objeto pinchado como color actual | Cuentagotas inclinado |

## Especificación técnica de los iconos

- **Formato**: SVG vectorial de 32×32 (lo rasterizo a PNG con Edge headless, igual
  que hice con el logo) o PNG directo de 32×32 con fondo transparente.
- **Trazo**: 2 px, color negro/gris oscuro #1A1A1A; detalles rojos #E81123 para
  elementos de puntada; azul #0066B3 para zoom/selección.
- **Fondo**: transparente (el botón ya pone gris #F0F0F0 y resalta azul al activarse).
- **Nombres de archivo** (los conecto automáticamente):
  `tool-select, tool-zoom, tool-pan, tool-run, tool-triple, tool-satin, tool-inputa,
  tool-fill, tool-polygon, tool-circle, tool-ellipse, tool-rect, tool-diamond,
  tool-hexagon, tool-arc, tool-lettering, tool-picker` (`.svg` o `.png`).

## Estado actual

- 17 herramientas operativas con hint contextual (barra de estado) y tooltip al
  pasar el puntero.
- **Iconos integrados**: colección `embroiderycraft-toolbox-icons` (png64, 64×64,
  fondo transparente) incrustada en el ejecutable con `include_bytes!`. Origen:
  zip del usuario → `assets\brand\toolbox\`.
- Paleta redimensionable (arrastrar el borde izquierdo del lienzo); celdas con
  icono de 24 px + etiqueta pequeña; rejilla de 2 columnas adaptable al ancho.
- **Deformación de texto**: al seleccionar un lettering, la cinta «Opciones»
  muestra *Curva*, *Enderezar*, *Onda* (amplitud y longitud de onda), *Arco* y
  *Rellenar…*. *Curva* crea una línea base Bézier editable en el lienzo
  (nodos y tiradores; doble clic en un tramo añade nodo, clic derecho en un nodo
  lo borra). *Rellenar…* traza el contorno de una imagen y reparte líneas de
  texto dentro de la silueta; la imagen no se añade al diseño.
- Menús completos (F3b): Editar con Deshacer/Rehacer (snapshots previos a cada
  mutación: digitalización, arrastre, Supr, propiedades), Cortar/Copiar/Pegar
  (portapapeles con offset de 10 mm), Seleccionar todo y Borrar. Ver con Zoom
  ±/100 %/Ajustar a la ventana y toggle de cuadrícula. Diseño > Propiedades,
  Objeto > Traer al frente/Enviar al fondo, Ayuda > Acerca de.
- Atajos: Ctrl+Z/Y (deshacer/rehacer), Ctrl+X/C/V (cortar/copiar/pegar),
  Ctrl+A (seleccionar todo), Supr (borrar selección).
- Paleta ampliada a los tres toolbars del diseño de referencia (Toolbox,
  Graphics Digitizing y Traditional Digitizing): selección libre/polígono/
  polilínea, reforma, nodos/ángulos, equipos, monogramas, desfases, formas a
  mano alzada, ángulo de puntada y agujeros. Catálogo completo y estado de cada
  herramienta: `docs/paleta-completa.md`.
- Pendiente: edición de puntada, envolventes y algunas herramientas de
  automatización.

### Digitalización automática y referencias

- **Imagen de fondo**: al importar una imagen como referencia, el lienzo la
  muestra con opacidad ajustable y el docker derecho (pestaña *Propiedades de
  objeto*) enseña una tarjeta con nombre, tamaño en mm, casilla *Visible en el
  lienzo*, opacidad y los botones *Cambiar…*, *Ajustar al diseño* y *Quitar*.
  La imagen no se guarda dentro del diseño.
- **Archivo → Nuevo** (y el primer icono del toolbar) deja el documento en
  blanco aunque haya una imagen de fondo: limpia también la referencia y la
  previsualización. No hace falta quitar la imagen antes.
- **Digitalización automática**: se puede lanzar sin un diseño abierto. Al
  elegir la imagen se abre una ventana con la miniatura sobre fondo a cuadros,
  la casilla *Quitar fondo (desde los bordes)* y una tolerancia. El recorte
  estima el color del fondo con la mediana del borde y solo borra el fondo
  conectado al marco, así que los blancos interiores de un logo se conservan.
  Después, *Trazar como rellenos* crea los objetos y los deja seleccionados.
- **Paletas Contornos/Rellenos**: con un objeto seleccionado, el clic aplica el
  motivo a la selección y enciende el relleno o el contorno si estaban
  apagados; sin selección queda como valor por defecto de los objetos nuevos.
- **Reforma**: el vértice se toma del punto donde se pulsó, así que pulsar y
  arrastrar siempre lo mueve (antes se perdía si el ratón se desplazaba unos
  píxeles antes de que egui reconociera el arrastre).
- Demos para revisar estas interfaces sin preparar archivos:
  `cargo run --release -- --bgreference` (imagen de fondo y su tarjeta) y
  `cargo run --release -- --autotrace` (anillo sobre documento en blanco con
  el diálogo de digitalización).
