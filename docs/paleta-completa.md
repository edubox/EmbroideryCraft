# Catálogo completo de herramientas

La paleta izquierda reproduce los tres toolbars del diseño de referencia.
Cada grupo muestra su herramienta activa. Si el grupo tiene más herramientas,
el botón lleva un **triángulo negro en la esquina inferior derecha**; mantén
pulsado el ratón sobre él o haz clic derecho para abrir una barra flotante con
todas las herramientas del grupo. Al elegir una, el icono del botón cambia y la
barra se cierra.

## Toolbox

| Grupo | Herramientas | Estado |
|---|---|---|
| Seleccionar | Seleccionar, Selección libre, Seleccionar actual, Selección polígono, Selección polilínea | Funcional |
| Reforma | Reforma; mostrar nodos, Bézier, ángulos y entrada/salida | Reforma, nodos, curvas Bézier y edición de puntadas funcionales |
| Lettering | Lettering | Funcional |
| Equipos / Monograma | Nombres de equipo, monogramas, ojales, puntada de base | Funcional (clic en el lienzo; monograma/equipo piden datos en un diálogo) |
| Desfases | Desfase simple, contornos/desfases, desfases abiertos, borde, mezcla múltiple | Funcional |
| Automatización | Digitalización automática, envolventes, conformado, fusión por espejo | Funcional (PNG a rellenos con opciones, texto sobre curva, pincel y espejo) |

## Graphics Digitizing

| Herramienta | Equivalente actual | Estado |
|---|---|---|
| Forma abierta | Corrida | Funcional |
| Forma cerrada | Relleno | Funcional |
| Columna | Entrada A | Funcional |
| Rectángulo / Elipse | Rectángulo / Elipse | Funcional |
| Formas básicas | Triángulo, estrella, corazón, cruz, rectángulo redondeado | Funcional |
| Mano alzada abierta | Trazo libre | Funcional |
| Mano alzada cerrada | Trazo libre cerrado | Funcional |

## Traditional Digitizing

| Herramienta | Estado |
|---|---|
| Corrida, Triple, Bean, Satén, Flecos (fringe), Entradas A/B/C, Relleno | Funcional |
| Flecos (faux chenille) | Funcional (satén anclado por un borde; conversión desde satén/columnas y hoja de producción) |
| Ángulo de puntada | Funcional (arrastrar una línea sobre un relleno) |
| Añadir / quitar / rellenar agujeros | Funcional (menú Puntada → Agujeros) |
| Editar puntada, conservar/omitir última puntada | Funcional (clic/arrastre/Supr en el lienzo; menú Puntada) |
| Lentejuelas (forma, fijación y volteo) | Funcional (ventana Puntada → Lentejuelas; simulación con anillos) |

## Iconos

Todos los iconos están integrados: el set de las 35 herramientas avanzadas
(`embroiderycraft-tools-advanced.zip`) y el de la interfaz
(`embroiderycraft-ui-icons.zip`). No quedan marcadores provisionales.

Los PNG viven en `assets/brand/toolbox/` (64×64, fondo transparente). Catálogo
de nombres y acciones: `docs/iconos.md`.

## Menús

La barra de menús tiene las 12 entradas del diseño de referencia:

`Archivo · Editar · Ver · Diseño · Objeto · Organizar · Función · Puntada ·
Gráficos · Configuración · Ventana · Ayuda`

Todas las entradas ejecutan ya una acción real o abren su ventana, entre ellas
abrir/guardar, deshacer/rehacer, portapapeles, duplicar, seleccionar por color o
tipo, transformaciones, alineación, zoom, visualización de capas, propiedades,
envío a máquina, conversión de tipo de puntada, ángulo de puntada, los dockers,
la importación de gráficos de referencia, el diseño inteligente/vectorización de
PNG, el catálogo de telas, el bastidor automático, las plantillas guardadas, los
recortes de bitmap, las funciones de parada/recorte, la calibración de pantalla
y el escáner.