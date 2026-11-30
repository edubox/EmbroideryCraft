# EmbroideryCraft — User Manual

**English** · [Español](manual.md)

**Version 1.0.0** · Licence GPL-3.0-or-later
Project: <https://github.com/edubox/EmbroideryCraft>

This manual explains, in plain words and with screenshots, how to install
EmbroideryCraft and how to use every part of the program: the start screen, the
editor, the tools, the newer windows and all the menus. You do not need to know
how to program or to speak the jargon of embroidery machines: technical terms
are explained as they appear.

> **About the interface language.** The program's interface is currently only in
> Spanish, so this manual shows the real on-screen labels in **bold** and gives
> the English meaning in parentheses the first time each one appears, for
> example **Archivo** (File). Menu paths keep the Spanish label so you can find
> them on screen.

---

## Contents

1. [What is EmbroideryCraft](#what-is-embroiderycraft)
2. [Download and install](#download-and-install)
   - [Windows](#windows)
   - [Linux](#linux)
3. [First launch](#first-launch)
4. [The editor at a glance](#the-editor-at-a-glance)
5. [The tools, one by one](#the-tools-one-by-one)
6. [Stitch types and their settings](#stitch-types-and-their-settings)
7. [Creating a design step by step](#creating-a-design-step-by-step)
8. [Object properties](#object-properties)
9. [Writing with Lettering](#writing-with-lettering)
10. [Importing a vector graphic](#importing-a-vector-graphic)
11. [Automatic digitizing and background removal](#automatic-digitizing-and-background-removal)
12. [3D garment view](#3d-garment-view)
13. [Splitting into multiple hoops](#splitting-into-multiple-hoops)
14. [Batch conversion](#batch-conversion)
15. [Tabs and work groups](#tabs-and-work-groups)
16. [Saving, exporting and sending](#saving-exporting-and-sending)
17. [The menus, one by one](#the-menus-one-by-one)
18. [Shortcuts and gestures](#shortcuts-and-gestures)
19. [Common problems](#common-problems)
20. [Uninstalling](#uninstalling)
21. [Licence and credits](#licence-and-credits)

---

## What is EmbroideryCraft

EmbroideryCraft is a desktop program to **create, edit and view embroidery
designs**. You work on a canvas measured in millimetres, you draw shapes and
lines, the program turns them into real stitches and the result is saved in the
formats that home and industrial machines read.

It serves three different tasks:

- **Digitize**: turn a drawing or an image into stitchable embroidery.
- **Edit**: open an embroidery that already exists (DST, PES, JEF…) and change
  colours, order, size or stitches.
- **Check**: see how it will look on a T-shirt or a towel before stitching,
  split it by hoops and prepare the files for the machine.

It is free software: you can use, copy and modify it freely under the
GPL-3.0-or-later licence.

---

## Download and install

Published versions are on the project's *releases* page:

<https://github.com/edubox/EmbroideryCraft/releases>

There are two packages, one for Windows and one for Linux. Both include the
program, the documentation and an installer that **does not need administrator
permissions**.

### Windows

1. Download `EmbroideryCraft-1.0.0-win64.zip`.
2. Right-click the ZIP and choose **Extract All…** (Extraer todo…). Extract the
   whole folder, for example to the Desktop or Downloads.
3. Open the extracted folder and run **`Instalar EmbroideryCraft.exe`**
   (Install EmbroideryCraft).
4. The installer shows the version it is going to install and the destination
   folder. You can change it with **Cambiar…** (Change…) and decide whether you
   want a desktop shortcut.

![EmbroideryCraft installer](img/22-instalador.png)

1. Installation folder. By default it is a user folder
   (`...\AppData\Local\Programs\EmbroideryCraft`), so administrator rights are
   not needed. **Cambiar…** lets you choose another one.
2. **Crear un acceso directo en el escritorio** (Create a desktop shortcut):
   tick it if you want the icon on the desktop.
3. **Instalar** (Install): copies the files and creates the Start menu
   shortcut.
4. **Cancelar** (Cancel): closes without touching anything.

5. When it finishes, the confirmation screen appears:

![Installation finished](img/23-instalador-listo.png)

1. **Cerrar** (Close): closes the installer.
2. **Abrir EmbroideryCraft** (Open EmbroideryCraft): starts the program right
   away.

The installer compares the package version with the one you already have
installed. If an older one exists, it updates it in the same place keeping your
settings; if it is the same, it lets you repair it.

> The installer and the uninstaller are **inside the ZIP**, next to the program.
> There is nothing else to download.

To open the program later: **Start → EmbroideryCraft**, the desktop shortcut or
the `embroiderycraft.exe` file in the installation folder.

### Linux

1. Download `EmbroideryCraft-1.0.0-linux-x86_64.tar.gz`.
2. Extract the package:
   `tar -xzf EmbroideryCraft-1.0.0-linux-x86_64.tar.gz`
3. Enter the folder and run the installer:
   `./instalar.sh`
   It installs into `~/.local` (your home folder) and creates the application
   menu launcher. It does not ask for an administrator password.
4. Open **EmbroideryCraft** from the applications menu.

If you prefer not to install anything, the `embroiderycraft` binary works
directly from the extracted folder.

---

## First launch

When you open the program, the **Comienzo** (Start) screen appears:

![Start screen](img/01-comienzo.png)

1. **Nuevo diseño** (New design): opens the editor with an empty canvas to start
   from scratch.
2. **Abiertos recientemente** (Recently opened): the last designs you opened. If
   it is the first time it will be empty; the **Abrir otro diseño…** (Open
   another design…) link opens the file browser.
3. **Ver el proyecto en GitHub** (View the project on GitHub): opens the project
   page in the browser.
4. **Versión** (Version): the version number you are using (1.0.0 in this
   manual).

From this screen you can also drag an embroidery file onto the window to open
it, or use **Archivo → Abrir…** (File → Open…) once inside the editor.

---

## The editor at a glance

The editor window is divided into fixed areas. The next screenshot numbers them:

![The EmbroideryCraft editor](img/02-editor.png)

1. **Menu bar** (Barra de menús): Archivo, Editar, Ver, Diseño, Objeto,
   Organizar, Función, Puntada, Gráficos, Configuración, Ventana and Ayuda. They
   are explained one by one later.
2. **Toolbar** (Barra de herramientas): frequently used buttons (new, open,
   save, print, undo, redo, cut, copy, paste…), the view toggles and the zoom
   controls.
3. **Position, size and scale readout**: shows the position and size of the
   selection in millimetres, and the applied scale.
4. **Colour nuevo and outlines** (Color nuevo y contornos): the colour that new
   objects will use and the available outline motifs.
5. **Fill motifs** (Motivos de relleno): the twelve fill patterns that can be
   applied with one click.
6. **Tool column** (Columna de herramientas): choose what to draw or what to
   edit. Each button can hold several tools: a **right-click** opens the group
   bar with all the variants.
7. **Canvas and hoop** (Lienzo y bastidor): the working area. The blue square is
   the hoop limit; the grid and rulers help you measure.
8. **Object properties** (Propiedades del objeto): the settings of the selected
   object (colour, stitch, density, effect, position…).
9. **Status bar** (Barra de estado): tips for the active tool, design
   measurements and pointer position in millimetres.
10. **Colorway**: thread combinations for the design. It lets you try colours
    without changing the geometry.

### The menu bar

The menus group everything that does not fit in buttons. The chapter
[The menus, one by one](#the-menus-one-by-one) goes through them completely, with
a screenshot of each one.

### The toolbar

From left to right:

- **Archivo** (File): new, open, save and print.
- **Edición** (Edit): undo, redo, cut, copy, paste and duplicate.
- **Vista** (View): show/hide stitches, grid and palettes; fit the hoop to the
  window; zoom in and out.
- **Paletas de herramientas** (Tool palettes): enable or disable the traditional
  palette and the graphics palette in the left column.
- **Controles de dibujo** (Drawing controls): when a tool is active, its options
  appear here (angle, density, mirror, etc.).
- **Utilidades** (Utilities): eyedropper, options, "Mis bastidores" (My hoops),
  stitch player and the information button.

Buttons with a small triangle have more options: hover the pointer over them to
read their name.

### The colour and stitch row

Below the toolbar there are three strips:

1. **Color nuevo** (New colour): the colour that will be applied to the next
   object. The first swatch is "no colour" (outline); the rest are threads from
   the palette.
2. **Contornos** (Outlines): twelve decorative motifs to embroider the edge of a
   shape.
3. **Rellenos** (Fills): twelve fill motifs (parallel lines, checks, waves, dots,
   etc.).

When you click a motif with an object selected, the change is applied to that
object; without a selection, it becomes the value for new objects.

### The tool column

It is organised in groups, separated by lines. Many groups show a single tool but
hide more: the **triangle** in the bottom-right corner warns that there are
variants, and **right-clicking the button** (or holding it down) opens a side bar
with all of them. The chapter
[The tools, one by one](#the-tools-one-by-one) details them all with the enlarged
button and the numbered bar.

### The canvas and the hoop

- The **grid** and the **rulers** are enabled in **Ver** (View).
- The **blue square** marks the hoop configured for the design. It can be hidden
  with **Ver → Mostrar límite del bastidor (guía azul)** (Show hoop limit (blue
  guide)).
- The **red crosshair** in the centre is the coordinate origin (0, 0).
- **Mouse wheel**: zooms in and out.
- **Middle mouse button** (or the Pan tool): pans the canvas.
- While drawing, **Shift** snaps to 1 mm steps and **Ctrl** to 10 mm steps.

### The properties panel

On the right, **Propiedades de objeto** (Object properties) shows the data of the
selected object. If there is no selection, it explains how to select. The content
changes with the object type: a fill is not the same as a satin line or a text.
It is explained in [Object properties](#object-properties).

### The status bar and the colorways

The bottom bar has three parts:

- **Left/centre**: the design name, the number of stitches, jumps and colour
  changes, the size in millimetres and the tool tip.
- **Right**: the display mode (for example "Plumetis Auto 90 %"), the program
  name and the pointer position.
- **Very bottom**: the **Colorway** selector and the threads of each colour.

---

## The tools, one by one

The left column gathers the tools in groups. The large button is the group's
**main** tool; if it has a small triangle in the bottom-right corner, it hides
more variants. **Right-click** (or holding it down) opens the bar with all of
them.

In the figures of this chapter, the button appears **enlarged and with a red
frame**; to its right is the bar that opens, with each tool numbered. The numbers
refer to the table that accompanies the figure.

### Selection

![Selection button and variants](img/herramientas/01-seleccion.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Selección (Selection) | Click an object; drag on empty space for the marquee; drag an object to move it; **Supr** (Del) deletes it. |
| 2 | Selección libre (Free selection) | Drag a closed stroke around the objects you want to select. |
| 3 | Seleccionar actual (Select current) | One click selects the object you touch, without a marquee. |
| 4 | Selección polígono (Polygon selection) | Mark vertices around the objects; close with **Enter** or on the first vertex. |
| 5 | Selección polilínea (Polyline selection) | Draw a line that touches the objects; **Enter** selects everything it touched. |

With several objects selected, the options bar offers align, mirror, rotate and
group.

### Reshape and visualization

![Reshape button and variants](img/herramientas/02-reforma.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Reforma (Reshape) | Select an object and drag its control points. Double-click a span to insert a point; right-click a point to delete it. |
| 2 | Nodos (Nodes) | Shows the control points of the selection. |
| 3 | Bézier | Shows the curve handles. |
| 4 | Ángulos (Angles) | Shows the stitch angle of each fill. |
| 5 | Entrada (Entry) | Shows the entry and exit points. |
| 6 | Puntada (Stitch) | Stitch-by-stitch editing: click to choose, drag to move, **Supr** deletes and **Ctrl+Z** undoes. |
| 7 | Última (Last) | Keeps the last stitch of the object. |
| 8 | Omitir (Skip) | Skips the last stitch, useful so the tie-off does not show. |

### Zoom and pan

![Zoom button and variants](img/herramientas/03-zoom-pan.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Zoom | A click zooms in, a right-click zooms out and dragging a rectangle enlarges that area. |
| 2 | Pan | Drags the canvas. The middle mouse button pans with any tool. |

### Run, triple and bean

![Run button and variants](img/herramientas/04-corridas.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Corrida (Run) | Click to place points; **Enter**, double-click or right-click finishes; **Retroceso** (Backspace) deletes the last point and **Esc** cancels. |
| 2 | Triple | Same, but each span is stitched three times (stronger). |
| 3 | Bean | Each span is stitched forward-back-forward; reinforcements and thick outlines. |

### Satin and fringe

![Satin button and variants](img/herramientas/05-saten-flecos.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Satén (Satin) | Mark the axis of the column with clicks and press **Enter**. The width is adjusted in Properties. |
| 2 | Flecos (Fringe) | Mark the anchoring line; the satin goes out to the chosen side (8 mm by default). For towels and tassel edges. |

### A, B and C entries

![Entry A button and variants](img/herramientas/06-entradas.png)

These are three ways of building a satin column between two edges:

| # | Tool | How to use it |
|---|---|---|
| 1 | Entrada A (Entry A) | Alternates points from both edges (A-B-A-B…). |
| 2 | Entrada B (Entry B) | For curved edges, with automatic smoothing. |
| 3 | Entrada C (Entry C) | Curved edges with a central run-stitch underlay. |

### Fill

![Fill button](img/herramientas/07-relleno.png)

**Relleno** (Fill) has no variants: it is the only button in the group. Trace the
closed outline with clicks and press **Enter** or right-click to fill. The angle
and density are changed in Properties or in the **Puntada** (Stitch) menu.

### Angle and holes

![Angle button and variants](img/herramientas/08-angulo-agujeros.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Ángulo (Angle) | Drag a line over a selected fill to set its stitch angle. |
| 2 | Agujero (Hole) | With a fill selected, draw the outline of the hole and press **Enter** or double-click. |
| 3 | Quitar (Remove) | Click inside a hole to open it again. |
| 4 | Rellenar (Fill in) | Click a fill to remove all its holes. |

### Basic shapes

![Shapes button and variants](img/herramientas/09-formas.png)

They are all drawn the same way: drag to mark the rectangle that contains them
(or make two clicks) and they remain as a fill, ready to change colour and
stitch. The arc is traced with three clicks.

| # | Shape | # | Shape |
|---|---|---|---|
| 1 | Polígono (Polygon) | 7 | Hexágono (Hexagon) |
| 2 | Círculo (Circle) | 8 | Triángulo (Triangle) |
| 3 | Elipse (Ellipse) | 9 | Estrella (Star) |
| 4 | Rectángulo (Rectangle) | 10 | Corazón (Heart) |
| 5 | Rectángulo redondeado (Rounded rectangle) | 11 | Cruz (Cross) |
| 6 | Diamante (Diamond) | 12 | Arco (Arc) |

### Freehand

![Freehand button and variants](img/herramientas/10-mano-alzada.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Mano alzada abierta (Open freehand) | Drag to draw a free run. |
| 2 | Mano alzada cerrada (Closed freehand) | Drag to draw a free fill. |

### Lettering and eyedropper

![Lettering button and variants](img/herramientas/11-lettering.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Lettering | Click on the canvas and type the text. It is explained in [Writing with Lettering](#writing-with-lettering). |
| 2 | Cuentagotas (Eyedropper) | Takes the colour of an object to use it as the new colour. |

### Teams, monogram, eyelet and base

![Teams button and variants](img/herramientas/12-equipos.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Equipos (Teams) | Click on the canvas and type the names, one per line; it creates one text object per name. |
| 2 | Monograma (Monogram) | Initials template with a frame and ornaments. |
| 3 | Ojal (Eyelet) | Generates an embroidered eyelet (piercing with satin tie-off). |
| 4 | Base | Base stitch layer (laydown) to fix the fabric before the fill. |

### Offsets, borders and blend

![Offset button and variants](img/herramientas/13-desfases.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Desfase (Offset) | Creates an outline parallel to the shape, at the given distance. |
| 2 | Contorno (Outline) | Several offset rings around a fill. |
| 3 | Abierto (Open) | Offset of an open line. |
| 4 | Borde (Border) | Adds a decorative border. |
| 5 | Mezcla (Blend) | Interpolates several shapes between two outlines (multi blend). |

### Automation

![Automation button and variants](img/herramientas/14-automatizacion.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Auto | Opens automatic digitizing of an image. |
| 2 | Envolvente (Envelope) | Warps a text or group along a curve. |
| 3 | Forma (Shape) | Shaping: push, pull and smooth the points of the selection. |
| 4 | Espejo (Mirror) | Mirror fusion of the selection. |

---

## Stitch types and their settings

Each object has a **stitch type** that is chosen when it is created and can be
changed later in Properties. The usual settings are:

- **Density / spacing** (Densidad / espaciado): separation between passes. Less
  separation = more thread and more body; more separation = lighter embroidery.
- **Angle** (Ángulo): direction of the fill passes.
- **Compensation** (Compensación): corrects the thread "pinch" when turning at
  corners.
- **Underlay**: base stitch under the fill, so the fabric does not sink.
- **Entry/exit** (Entrada/salida): where the object starts and ends.
- **Repetitions** (Repeticiones): how many times the same object is stitched.

### Run, triple and bean

They are lines. The run is the basic one; the triple reinforces; the bean makes
three passes per span and is used in small letters and outlines.

### Satin

A column of close passes that covers a strip. The **width** and **density** are
adjusted. It is the stitch of letter edges and shiny outlines.

### Fill and effects

The normal fill makes parallel passes inside a shape. Besides the classic fill
there are effects that replace it without changing the geometry:

- **E-stitch**, **Florentine**, **Irregular**, **Liquid** and **Flex division**
  are in **Puntada → Efectos** (Stitch → Effects).
- **Aplique** (Appliqué), **Punto de cruz** (Cross stitch) and **Encaje FSL**
  (FSL lace) are chosen in **Propiedades → Efecto → Tipo** (Properties → Effect →
  Type).

The **Intensidad** (Intensity) field changes the size of the effect. To remove an
effect: **Puntada → Efectos → Quitar efecto** (Stitch → Effects → Remove effect).

### Appliqué

It fills the shape leaving a margin to place and stitch a piece of fabric. It is
the stitch of names and badges with overlaid fabric. The intensity is the margin
(in millimetres). Typical flow:

1. Draw or import the shape.
2. In Properties choose **Efecto → Aplique** (Effect → Appliqué).
3. Adjust the intensity (margin) to the thickness of the fabric.
4. Stitch the guide first, place the fabric and finish the satin border.

### Cross stitch

It fills with X-shaped crosses on a grid, like cross-stitch embroidery. The
intensity controls the size of the cross. It looks best on large shapes with
little detail density.

### FSL lace

Free-standing lace: a dense satin border and an inner lattice of bars that holds
itself up. It is stitched on **water-soluble film** and then trimmed. The
intensity adjusts the thickness of the lattice.

### Fringe

The **Flecos** (Fringe) object creates a satin strip with fringe to one side. In
Properties you adjust the length, separation and style. These objects are
stitched first; the production sheet
(**Archivo → Guardar hoja de producción…**, File → Save production sheet…)
reminds you of the steps.

### Sequins

It fills a shape with simulated sequin discs (satin ring and central tack). It is
enabled from **Gráficos → Lentejuelas** (Graphics → Sequins) and the diameter,
separation and flipping are adjusted in Properties.

---

## Creating a design step by step

1. **Archivo → Nuevo diseño** (File → New design), or the **Nuevo diseño** button
   on the Start screen.
2. Choose the hoop in **Diseño → Auto bastidor…** (Design → Auto hoop…) or in
   **Mis bastidores** (My hoops). The blue square on the canvas shows the
   available area.
3. Select a shape tool (for example **Círculo**, Circle) and drag on the canvas.
4. Change the colour in the **Color nuevo** (New colour) row and choose a
   **Relleno** (Fill).
5. Adjust angle and density in the Properties panel.
6. Add more objects: letters, shapes, lines.
7. Order the sewing in **Objeto → Secuenciar → Orden de puntada…** (Object →
   Sequence → Stitch order…).
8. Check the result in **Ver → Vista 3D (prenda)…** (View → 3D view (garment)…).
9. Save the project with **Archivo → Guardar** (File → Save) and export the
   machine file with **Archivo → Exportar archivo de máquina…** (File → Export
   machine file…).

Tip: work with **Shift** to move in 1 mm steps and **Ctrl** for 10 mm steps.
**Ctrl+Z** undoes up to 100 steps.

---

## Object properties

The right panel shows, depending on the object:

- **Position and size** (Posición y tamaño): X, Y, width, height and scale. Exact
  values can be typed.
- **Colour** (Color): thread of the object and outline colour.
- **Stitch type** (Tipo de puntada): run, satin, fill, fringe, sequins, text…
- **Density / spacing**, **angle**, **compensation** and **underlay**.
- **Effect** (Efecto): type and intensity (Appliqué, Cross stitch and FSL are
  here).
- **Fill and outline motif** (Motivo de relleno y de contorno).
- **Repetitions** (Repeticiones) and **skip last stitch** (omitir última
  puntada).
- **Lock** (Bloqueo): prevents moving or editing the object without unlocking
  it.

Changes are applied instantly and can be undone. With several objects selected,
the panel lets you apply a common value.

---

## Writing with Lettering

1. Choose the **Lettering** tool.
2. Click on the canvas where you want the text.
3. Type in the text box. **Enter** creates a new line; the confirm button applies
   the text.
4. In Properties choose the font, the height, the letter spacing and the stitch
   type (usually satin).
5. For fine adjustments open **Diseño → Crear letra…** (Design → Create letter…)
   or **Configuración → Administrar letras refinadas…** (Settings → Manage
   refined letters…), where manual *kerning* pairs can be added.

EmbroideryCraft includes three free fonts (Noto Sans, Noto Sans Bold and Noto
Serif) and also uses the fonts installed on the system. The font picker's search
field filters by name.

If the text has accents or eñes, there is no problem: they are converted to
curves when compiling.

---

## Importing a vector graphic

Vector drawings (those made with curves, not pixels) are imported as **editable
objects**: each shape becomes a fill or a run, with the closest thread from the
palette.

1. Open **Gráficos → Importar vectorial (SVG, EPS, AI)…** (Graphics → Import
   vector (SVG, EPS, AI)…).
2. Choose the file. The following are supported:
   - **SVG** (Inkscape, Illustrator, Figma, CorelDRAW…).
   - Classic **EPS/PS**.
   - Classic **AI** (the one Illustrator saves as PostScript).
3. Accept. The shapes appear centred on the canvas, selected.

![Design imported from an SVG](img/15-importar-vectorial.png)

1. Objects created from the vector, already selected.
2. Design object counter.
3. Properties of the selection.
4. Selection options (mirror, rotate).

The open dialog is the usual system one:

![Dialog to choose the vector file](img/16-dialogo-vectorial.png)

1. **Nombre** (Name): chosen file.
2. **Tipo** (Type): vector format filter.
3. **Abrir** (Open).

> **Modern AI files**: if the `.ai` was saved with the PDF compatibility option,
> the program cannot read it and warns you. Open it in Illustrator and save it as
> **SVG** or as **EPS**.

Holes are detected by nesting: a shape inside another becomes a hole in the fill.
Colours are assigned to the closest thread in the palette; they can be changed
one by one afterwards.

---

## Automatic digitizing and background removal

It turns an image (PNG, JPG or WebP) into fills. It is the quick way for a logo
or a drawing with few colours.

It also accepts an **`.EMB`**: the file's preview (the design simulation) is
taken from it and digitized like an image. It is the way to recover a design when
you do not have the `.DST` at hand, although the result depends on the preview
resolution.

1. **Gráficos → Digitalización automática (PNG, JPG, WebP)…** (Graphics →
   Automatic digitizing (PNG, JPG, WebP)…).
2. Click **Elegir imagen…** (Choose image…) and open the file.
3. The preview shows the image. The colour squares are the background that will
   be discarded.
4. Adjust the tolerance and, if needed, **click on an area of the preview**: the
   **whole connected area of that same colour** is erased (with the set
   tolerance). It is the quick way to remove an irregular background.
5. Click **Trazar como rellenos** (Trace as fills).

![Automatic digitizing](img/21-digitizacion-auto.png)

1. **Elegir imagen…** / **Quitar** (Choose image… / Remove): loads or discards the
   image.
2. **Quitar fondo (desde los bordes)** (Remove background (from the edges)):
   removes the background touching the edge.
3. **Tolerancia de fondo** (Background tolerance): how similar a colour is to the
   background to be erased.
4. **Recortes a mano** (Manual cuts): **Deshacer último** (Undo last) and
   **Restablecer recortes** (Reset cuts).
5. **Ancho del diseño** (Design width): final size in millimetres.
6. **Umbral de blanco** (White threshold): what is considered white (useful in
   scans).
7. **Conservar agujeros interiores** (Keep inner holes): keeps the holes in the
   drawing.
8. **Trazar como rellenos** / **Cerrar** (Trace as fills / Close).

Tips:

- Start with a low tolerance (10–24) and raise it only if background remains.
- The **minimum area** (área mínima) discards small stains; the
  **simplification** (simplificación) smooths jagged edges.
- Each erase click can be undone; **Restablecer recortes** returns to the initial
  state.

---

## 3D garment view

It is used to see the embroidery on a fabric before stitching it.

1. Open **Ver → Vista 3D (prenda)…** (View → 3D view (garment)…).
2. Choose the garment and rotate the view with the mouse.

![3D view](img/17-vista3d.png)

1. **Prenda** (Garment): Flat fabric (Tela plana), T-shirt (Camiseta) or Towel
   (Toalla).
2. **Mostrar prenda** (Show garment) and **Girar solo** (Auto-rotate): hides the
   garment to see only the embroidery, or makes it turn slowly.
3. **Volumen del hilo** (Thread volume): apparent thickness of the thread.
4. **Zoom** and **Centrar vista** (Centre view).
5. **Zona 3D** (3D area): drag to rotate and use the wheel to zoom in.
6. Count of stitches being shown.

The 3D view is an appearance simulation, it does not change the design. Closing
the window returns to the 2D canvas without modifying anything.

---

## Splitting into multiple hoops

When a design does not fit in the machine's hoop, it is split into pieces that do
fit, with an overlap margin to align the seam.

1. Select the objects you want to split (or everything with **Ctrl+A**).
2. Open **Archivo → Dividir en varios bastidores…** (File → Split into multiple
   hoops…).
3. Set the hoop, the overlap and the name pattern.
4. Click **Calcular piezas** (Calculate pieces).
5. Review the preview and click **Crear pestañas** (Create tabs) to open each
   piece as a grouped tab, or **Exportar piezas…** (Export pieces…) to save the
   files.

![Split into multiple hoops](img/18-dividir-bastidores.png)

1. **Bastidor** (Hoop): machine width × height. **Usar el lienzo** (Use the
   canvas) takes the hoop of the current design.
2. **Solape entre piezas** (Overlap between pieces): how much the pieces overlap
   to stitch them aligned.
3. **Nombres** (Names): pattern with the labels `{nombre}`, `{Fila}`, `{Col}`,
   `{n}` and `{fecha}`.
4. **Calcular piezas**, **Crear pestañas**, **Exportar piezas…**.
5. Summary: number of pieces, columns and rows.
6. Preview with each piece numbered (1-1, 1-2…).

If the design has no editable objects (for example, an imported embroidery
without outlines), the program warns that there is nothing to split; in that case
you must use **Función → Reconocer objetos/contornos** (Function → Recognise
objects/outlines) or draw the shapes.

---

## Batch conversion

It converts many files at once, with automatic names and optional splitting by
hoop.

1. Open **Archivo → Conversión por lotes…** (File → Batch conversion…).
2. Add files or a whole folder.
3. Choose the output folder, the format and the name pattern.
4. Click **Convertir** (Convert). The status bar shows the progress and the
   result.

![Batch conversion](img/20-conversion-lotes.png)

1. **Añadir archivos…** (Add files…): selects one or several files.
2. **Añadir carpeta…** (Add folder…): adds all the embroideries in a folder.
3. **Carpeta de salida** (Output folder): where the results are saved.
4. **Formato** (Format) and **Nombres** (Names): destination format and file name
   template. The available labels are `{nombre}`, `{n}`, `{nn}`, `{Fila}`,
   `{Col}`, `{formato}` and `{fecha}`.
5. **Convertir**.

If you tick **Dividir por bastidor** (Split by hoop), each file is split as in the
previous chapter and all the pieces are generated.

---

## Tabs and work groups

The editor can have several documents open at the same time, each in a tab. Tabs
can be organised in **groups** and the window can be split to see two documents
at once.

![Tabs of several documents](img/19-pestanas-grupos.png)

- Each tab shows the document name.
- **Right-click a tab → Grupo de pestañas** (Tab group) assigns that tab to one of
  the five groups (a coloured dot identifies it).
- **Ventana → Nuevo grupo de pestañas…** (Window → New tab group…) puts the active
  tab in the first free group.
- **Ventana → Mover a grupo de pestañas → Grupo 1–5** (Window → Move to tab
  group → Group 1–5) moves the active tab; **Quitar del grupo** (Remove from
  group) takes it out of all of them.
- **Ventana → Dividir ventana** (Window → Split window) (or **Ver → Dividir la
  ventana en dos vistas**, View → Split the window into two views) shows two
  views side by side.
- **Ventana → Eliminar mosaico** (Window → Remove tile) returns to the single
  view.

![Window → Move to tab group and its submenu](img/24-menu-ventana-grupos.png)

In the figure, **Dividir ventana** is available and **Eliminar mosaico** appears
in grey: each entry is enabled only when the window is in the opposite state. In
the submenu, **Quitar del grupo** is enabled only if the tab already belongs to
one.

When creating pieces with **Dividir en varios bastidores**, the pieces open as
tabs inside a group, so they can be stitched in order.

---

## Saving, exporting and sending

### Saving the project

**Archivo → Guardar** (File → Save) and **Guardar como…** (Save as…) save the
project with the editable objects, the colorways and the settings. It is the file
you keep working with.

### Exporting the embroidery

**Archivo → Exportar archivo de máquina…** (File → Export machine file…) saves
the design in the machine format. Available formats:

| Format | Read | Write |
|---|---|---|
| DST (Tajima) | Yes | Yes |
| EXP (Melco) | Yes | Yes |
| PES / PEC (Brother) | Yes | Yes |
| JEF (Janome) | Yes | Yes |
| VP3 (Pfaff) | Yes | Yes |
| XXX (Singer) | Yes | Yes |
| HUS (Husqvarna) | Yes | No |
| SEW (Janome) | Yes | Yes |
| PCS / PCQ / PCD (Pfaff) | Yes | Yes |
| U01 (Barudan) | Yes | Yes |
| JPX (Janome) | Yes | No |
| SHV (Husqvarna Viking) | Yes | No |

**EMB** does not appear as an openable design because it does not store stitches:
it is an object-based digitizing container (satin, fill, lettering) and does not
include the stitch list. What you can do is use its **preview** as a reference
image: in **Importar gráfico** (Import graphic) or in **Digitalización
automática** (Automatic digitizing), choose the `.EMB` and EmbroideryCraft
extracts the design simulation (for example, 256 × 256 px) to trace over or
digitize again. If you need the original stitches, export them as **DST** from
the program that created the file and open them here; DST is the default working
format.

### Other outputs

- **Generar salidas…** (Generate outputs…): creates PNG, SVG and DST in a folder,
  with the design name.
- **Exportar para Caydo (PES + DST + EXP)…** (Export for Caydo (PES + DST +
  EXP)…): copies the three formats to a folder with short uppercase names, so the
  machine can pick the best one. The CE01 has no cable connection: copy that
  folder to the USB drive and plug it into the machine.
- **Exportar diseño como vector…** (Export design as vector…): saves an SVG.
- **Capturar diseño como bitmap…** (Capture design as bitmap…): saves a PNG with
  the current view.
- **Guardar hoja de producción…** (Save production sheet…): text with the sewing
  instructions (especially for fringe).

### Sending to the machine

- **Archivo → Enviar a máquina (Stitch Manager)…** (File → Send to machine
  (Stitch Manager)…): serial port, TCP/LAN, watched folder or simulator
  connection. It is configured in **Configuración → Hardware Setup (conexiones de
  máquina)…** (Settings → Hardware Setup (machine connections)…).
- **Archivo → Enviar a cola…** (File → Send to queue…): adds the job to a queue
  that sends pending jobs in order to one or several machines.

---

## The menus, one by one

> EmbroideryCraft shows the complete menus of a professional editor. All the
> elements described here perform a real action; the formats and functions that
> are not yet imported are indicated in their own sections.

### File (Archivo)

![Archivo menu](img/03-menu-archivo.png)

| Item | What it does |
|---|---|
| Nuevo diseño (New design) | Opens an empty canvas. |
| Nuevo de plantilla (New from template) | Catalogue of template drawings to start from. |
| Abrir… (Open…) | Opens an embroidery (DST, EXP, PES, PEC, JEF, VP3, XXX, HUS, SEW, PCS, U01, SHV, JPX). |
| Abrir reciente (Open recent) | Latest designs; includes "Cargar diseño de ejemplo" (Load sample design). |
| Cerrar / Cerrar todo (Close / Close all) | Closes the active document or all of them. |
| Guardar / Guardar como… (Save / Save as…) | Saves the editable project. |
| Guardar como plantilla… (Save as template…) | Saves the design as a template (monogram, team…). |
| Imprimir… / Vista previa de impresión… (Print… / Print preview…) | Opens the print view. |
| Importar bordado… (Import embroidery…) | Same as Open, meant to bring an embroidery into another. |
| Importar gráfico… (Import graphic…) | Adds a reference image (PNG, JPG, WebP) or the preview of an `.EMB`. |
| Exportar archivo de máquina… (Export machine file…) | Saves in the machine format. |
| Generar salidas… (Generate outputs…) | PNG + SVG + DST in a folder. |
| Exportar para Caydo (PES + DST + EXP)… (Export for Caydo…) | Three formats for the USB drive folder. |
| Dividir en varios bastidores… (Split into multiple hoops…) | Splits the design into pieces. |
| Conversión por lotes… (Batch conversion…) | Converts many files at once. |
| Enviar a máquina (Stitch Manager)… (Send to machine…) | Sends over serial, network or folder. |
| Enviar a cola… (Send to queue…) | Adds the job to the sending queue. |
| Exportar diseño como vector… (Export design as vector…) | Saves an SVG. |
| Capturar diseño como bitmap… (Capture design as bitmap…) | Saves a PNG. |
| Guardar hoja de producción… (Save production sheet…) | Sewing instructions in text. |
| Propiedades del diseño… (Design properties…) | Summarises size, stitches, jumps and colours. |
| Salir (Exit) | Closes the program. |

### Edit (Editar)

![Editar menu](img/04-menu-editar.png)

| Item | What it does |
|---|---|
| Deshacer / Rehacer (Undo / Redo) | Reverts or repeats the last change (100 steps). |
| Cortar / Copiar / Pegar (Cut / Copy / Paste) | Normal clipboard. |
| Pegar después del seleccionado (Paste after the selected one) | Pastes the object just behind the current one. |
| Pegar especial (Paste special) | Paste variants (in place, centred…). |
| Duplicar / Duplicar con desplazamiento (Duplicate / Duplicate with offset) | Copies the selection. |
| Borrar (Delete) | Removes the selection. |
| Seleccionar todo / Deseleccionar todo (Select all / Deselect all) | Everything or nothing. |
| Seleccionar por color (Select by colour) | Selects the objects of the same thread. |
| Seleccionar por tipo de puntada (Select by stitch type) | Groups by run, satin, fill… |
| Cerrar forma (Close shape) | Closes an open outline. |
| Invertir (Invert) | Inverts the direction of the shape. |
| Suavizar curvas (Smooth curves) | Reduces angular vertices. |
| Transformar (Transform) | Move, scale, rotate and skew with values. |
| Envolvente (Envelope) | Warps the selection with a curve. |
| Mostrar (Show) | Filters which layers are visible. |
| Zoom / Pan | Navigation. |
| Vista anterior (Previous view) | Returns to the previous view. |

### View (Ver)

![Ver menu](img/05-menu-ver.png)

| Item | What it does |
|---|---|
| Zoom + / Zoom − / Zoom 100 % | Zoom levels. |
| Ajustar a la ventana (Fit to window) | Fits the whole design. |
| Zoom a la selección / al bastidor (Zoom to selection / to hoop) | Frames the selection or the hoop. |
| Pan | Pan mode. |
| Mostrar cuadrícula (Show grid) | Background grid. |
| Mostrar límite del bastidor (guía azul) (Show hoop limit (blue guide)) | Blue hoop square. |
| Mostrar reglas y guías (Show rulers and guides) | Rulers and guide lines. |
| Mostrar puntadas (Show stitches) | Real stitches of the embroidery. |
| Mostrar nodos / ángulos / entrada-salida (Show nodes / angles / entry-exit) | Control layers. |
| Mostrar orden y sentido de costura (Show sewing order and direction) | Stitching sequence. |
| Orden de puntada… (Stitch order…) | Opens the sequence window. |
| Mostrar contornos / puntos de aguja / conectores / funciones / repeticiones (Show outlines / needle points / connectors / functions / repetitions) | Display layers. |
| Importar gráfico… (Import graphic…) | Reference image. |
| Mostrar vectores / Atenuar fondo / Mostrar producto / Mostrar bling / Voltear lentejuelas (Show vectors / Dim background / Show product / Show bling / Flip sequins) | Appearance options. |
| Ajustar (snap) / Unidades (Snap / Units) | Snapping grid and units (mm, inches). |
| TrueView | Thick thread with shadow. |
| Dividir la ventana en dos vistas (Split the window into two views) | Two canvases at once. |
| Vista 3D (prenda)… (3D view (garment)…) | Simulation on a garment. |
| Reproductor de puntadas… (Stitch player…) | Plays the embroidery step by step. |
| Actualizar pantalla (Refresh screen) | Redraws the window. |

### Design (Diseño)

![Diseño menu](img/06-menu-diseno.png)

| Item | What it does |
|---|---|
| Propiedades del diseño… (Design properties…) | General design data. |
| Seleccionar formato de máquina… (Select machine format…) | Default export format. |
| Configuración de formato de máquina… (Machine format settings…) | Fine settings of the format. |
| Auto tela… (Auto fabric…) | Chooses the fabric and adapts the density. |
| Auto bastidor… (Auto hoop…) | Fits the hoop to the design size. |
| Colores de fondo y visualización… (Background and display colours…) | Fabric and interface colour. |
| Inicio y fin automáticos… (Automatic start and end…) | Automatic tie-offs and entries. |
| Eliminar puntadas pequeñas… (Remove small stitches…) | Cleans leftover stitches. |
| Repeticiones… (Repetitions…) | Design repetition pattern. |
| Hacer propiedades actuales / Aplicar propiedades actuales (Make current properties / Apply current properties) | Copies settings between objects. |
| Aplicar estilo (Apply style) | Applies a saved style. |
| Crear motivo… (Create motif…) | Creates a fill or outline motif. |
| Crear división de programa… (Create programme split…) | Splits a long design into stops. |
| Crear letra… (Create letter…) | Turns a drawing into a letter. |
| Envolvente para lettering… (Envelope for lettering…) | Text on a curve. |
| Editar curva de texto… (Edit text curve…) | Adjusts the text curve. |
| Enderezar texto (Straighten text) | Removes the deformation. |
| Rellenar con texto (imagen)… (Fill with text (image)…) | Text that fills a shape. |
| Conformado por pincel… (Brush shaping…) | Warps with a brush. |
| Actualizar kerning… (Update kerning…) | Adjusts the space between letters. |
| Crear forma/fijación de lentejuela… (Create sequin shape/tack…) | Prepares sequins. |
| Colorway | Manages thread combinations. |
| Hilos… (Threads…) | Palette editor. |
| Fondo… (Background…) | Fabric colour and texture. |

### Object (Objeto)

![Objeto menu](img/07-menu-objeto.png)

| Item | What it does |
|---|---|
| Propiedades… (Properties…) | Opens the object settings. |
| Color | Changes the object thread. |
| Traer al frente / Enviar al fondo / Traer adelante / Enviar atrás (Bring to front / Send to back / Bring forward / Send backward) | Layer order. |
| Grupo / Desagrupar (Group / Ungroup) | Groups or separates objects. |
| Bloquear / Desbloquear todo (Lock / Unlock all) | Protects objects from changes. |
| Ramificación / Redwork (Branching / Redwork) | Branching line styles. |
| Aplicar unión más cercana (Apply nearest join) | Joins nearby strokes. |
| Descomponer (Break apart) | Separates a compound object. |
| Secuenciar (Sequence) | Sewing order. |
| Alinear / Espaciar uniformemente / Mismo tamaño (Align / Space evenly / Same size) | Organisation. |
| Dar forma (Shape) | Outline shaping. |
| Eliminar solapamientos (Remove overlaps) | Cleans crossings between objects. |
| Penetraciones / Taladros (Penetrations / Punches) | Adds or removes piercings. |
| Convertir a (Convert to) | Changes the object type. |
| Invertir dirección (Invert direction) | Changes the stitch direction. |

### Organise (Organizar)

![Organizar menu](img/08-menu-organizar.png)

| Item | What it does |
|---|---|
| Alinear (Align) | Aligns several objects (left, centre, right, top, middle, bottom). |
| Distribuir (Distribute) | Spreads the space between objects. |
| Espaciar uniformemente (Space evenly) | Equal gaps. |
| Mismo tamaño (Same size) | Matches width, height or both. |
| Traer al frente / Enviar al fondo / Traer adelante / Enviar atrás (Bring to front / Send to back / Bring forward / Send backward) | Layer order. |
| Agrupar / Desagrupar (Group / Ungroup) | Object group. |
| Bloquear / Desbloquear todo (Lock / Unlock all) | Protection. |
| Espejo horizontal / vertical (Horizontal / vertical mirror) | Mirrors the selection. |
| Fusión por espejo (Mirror fusion) | Mirrors and joins the strokes that match. |
| Girar 90° ↶ / ↷ (Rotate 90°) | Quick rotation. |
| Inclinar +15° / −15° (Skew ±15°) | Quick skew. |
| Transformar con valores… (Transform with values…) | Move, scale, rotate and skew with numbers. |

### Function (Función)

![Función menu](img/09-menu-funcion.png)

| Item | What it does |
|---|---|
| Insertar parada (Insert stop) | Stops the machine at that point (colour change or application). |
| Insertar remate (Insert tie-off) | Reinforces the start or the end. |
| Insertar recorte (Insert trim) | Orders the thread to be cut. |
| Insertar puntada vacía / salto vacío (Insert empty stitch / empty jump) | Adds a stitch or a jump without sewing. |
| Insertar función… / Borrar función / Editar función (Insert function… / Delete function / Edit function) | Manages functions between stitches. |
| Generar puntadas (Generate stitches) | Recompiles the objects into stitches. |
| Selección de edición de puntadas (Stitch editing selection) | Enables stitch-by-stitch editing. |
| Restaurar puntadas generadas (Restore generated stitches) | Discards manual stitch changes. |
| Procesar puntadas… (Process stitches…) | Cleans and optimises the sequence. |
| Reconocer objetos/contornos (Recognise objects/outlines) | Turns stitches into editable objects. |
| Dividir objeto (Split object) | Splits an object in two. |
| Penetraciones / Taladros (Penetrations / Punches) | Piercings and holes. |

### Stitch (Puntada)

![Puntada menu](img/10-menu-puntada.png)

| Item | What it does |
|---|---|
| Tipo de puntada (Stitch type) | Changes run, satin, fill, fringe… |
| Ángulo de puntada (Stitch angle) | Sets the angle of the passes. |
| Densidad… (Density…) | Separation between passes. |
| Underlay automático (Automatic underlay) | Automatic base stitch. |
| Compensación… (Compensation…) | Corrects corners and turns. |
| Agujeros (Holes) | Adds, removes or fills holes. |
| Desfases (Offsets) | Parallel outlines. |
| Monograma y equipos (Monogram and teams) | Special texts. |
| Efectos (Effects) | E-stitch, Florentine, Irregular, Liquid, Flex division and remove effect. |
| Motivos (Motifs) | Stitch, fill and outline motifs. |
| Eliminar puntadas pequeñas (Remove small stitches) | Cleans stitches below a threshold. |
| Generar puntadas (Generate stitches) | Recompiles the design. |

### Graphics (Gráficos)

![Gráficos menu](img/11-menu-graficos.png)

| Item | What it does |
|---|---|
| Digitalización automática (PNG, JPG, WebP)… (Automatic digitizing…) | Image → fills. |
| Importar gráfico… (Import graphic…) | Reference image. |
| **Importar vectorial (SVG, EPS, AI)…** (Import vector…) | Vector drawing → editable objects. |
| Escanear gráfico… (Scan graphic…) | Scanner as source. |
| Diseño inteligente instantáneo / Diseño inteligente… (Instant smart design / Smart design…) | Vectorization with settings. |
| Conservar objetos gráficos (Keep graphic objects) | Keeps the objects when reimporting. |
| Método de coincidencia de color (Colour matching method) | How the thread is assigned to each colour. |
| Preparar colores de bitmap / Recortar bitmap / Quitar recorte / Finalizar recorte (Prepare bitmap colours / Crop bitmap / Remove crop / Finish crop) | Image retouching. |
| Auto trazar a vectores (PNG, JPG, WebP)… (Auto trace to vectors…) | Traces vector outlines. |
| Ajustar bitmap (Adjust bitmap) | Image position and size. |
| Foto-bordado (retrato)… (Photo-stitch (portrait)…) | 2–8 colour portraits. |
| Photo Flash | Photographic effect. |
| Añadir colores de bitmap (Add bitmap colours) | Adds colours to the palette. |
| Lentejuelas (Sequins) | Sequin fill. |

### Settings (Configuración)

![Configuración menu](img/12-menu-configuracion.png)

| Item | What it does |
|---|---|
| Hardware Setup (conexiones de máquina)… (Hardware Setup (machine connections)…) | Ports, network and sending folders. |
| Opciones… (Options…) | General preferences. |
| Administrar cartas de hilos… (Manage thread charts…) | Thread palettes. |
| Administrar telas automáticas… (Manage automatic fabrics…) | Fabric catalogue. |
| Administrar estilos… (Manage styles…) | Saved styles. |
| Mis bastidores… (My hoops…) | Hoop sizes. |
| Repeticiones… (Repetitions…) | Repetition patterns. |
| Formato de exportación… (Export format…) | Default format. |
| Administrar motivos… (Manage motifs…) | Fill and outline motifs. |
| Administrar letras refinadas… (Manage refined letters…) | Fonts and kerning. |
| Administrar formas/fijaciones de lentejuela… (Manage sequin shapes/tacks…) | Sequin catalogue. |
| Administrar alfabetos… (Manage alphabets…) | Lettering alphabets. |
| Convertir fuente TrueType… (Convert TrueType font…) | Turns a font into embroidery letters. |
| Connection Manager setup… | Multiple connections. |
| Configuración de máquina de bling… (Bling machine settings…) | Rhinestone machines. |
| Calibrar pantalla… (Calibrate screen…) | Monitor scale adjustment. |
| Configuración de escáner… (Scanner settings…) | Scanner. |
| Runtime de máquina… (Machine runtime…) | Execution on the machine. |

### Window (Ventana)

![Ventana menu](img/13-menu-ventana.png)

| Item | What it does |
|---|---|
| Propiedades de objeto (Object properties) | Shows or hides the right panel. |
| Lista color-objeto (Colour-object list) | List of objects by colour. |
| Hilos (Threads) | Thread palette. |
| Clipart de bordado (Embroidery clipart) | Drawing library. |
| Nuevo grupo de pestañas… (New tab group…) | Puts the active tab in the first free group (maximum five). |
| Mover a grupo de pestañas (Move to tab group) | Submenu with Group 1–5 and Remove from group for the active tab. |
| Dividir ventana / Eliminar mosaico (Split window / Remove tile) | Two views of the same document or a single one. |
| Tema (Theme) | Light or dark. |
| Barras de herramientas (Toolbars) | Shows or hides bars and groups. |
| Dockers | Dockable panels. |
| Kiosco de lettering (Lettering kiosk) | Full-screen lettering view. |
| Más ventanas… (More windows…) | Additional windows. |

Tab groups and tiling are explained in detail in
[Tabs and work groups](#tabs-and-work-groups); the screenshot of the **Mover a
grupo de pestañas** submenu is there.

### Help (Ayuda)

![Ayuda menu](img/14-menu-ayuda.png)

| Item | What it does |
|---|---|
| Temas de ayuda (Help topics) | Built-in help. |
| Documentación (GitHub) (Documentation (GitHub)) | Opens the project documentation. |
| Cargar diseño de ejemplo (Load sample design) | Loads a demo design. |
| Comprobar actualizaciones (Check for updates) | Checks whether a new version exists. |
| Acerca de EmbroideryCraft… (About EmbroideryCraft…) | Version, licence and credits. |

---

## Shortcuts and gestures

| Action | How |
|---|---|
| Undo / Redo | `Ctrl+Z` / `Ctrl+Y` |
| Cut / Copy / Paste | `Ctrl+X` / `Ctrl+C` / `Ctrl+V` |
| Select all / Deselect | `Ctrl+A` / `Esc` |
| Delete selection | `Supr` (Del) |
| Move in 1 mm steps | Hold `Shift` while dragging |
| Move in 10 mm steps | Hold `Ctrl` while dragging |
| Zoom in / out | Mouse wheel |
| Pan the canvas | Middle mouse button, or the Pan tool |
| Finish a shape or line | `Enter`, double-click or right-click |
| Cancel the current drawing | `Esc` |
| Delete the last point | `Retroceso` (Backspace) |
| Open the variants of a tool group | Right-click the group button |

---

## Common problems

**The window looks black or does not start.**
This happens on virtual machines without graphics acceleration. The official
package includes the software rendering libraries; if you copied only the `.exe`,
use the complete ZIP folder again.

**The installer says a version already exists.**
That is normal: it compares the package version with the installed one and offers
to update or repair. Your designs and settings are not deleted.

**I cannot find the program after installing.**
Search for "EmbroideryCraft" in the Start menu. On Windows it is also in
*Installed apps* so you can uninstall it. On Linux, in the applications menu or
in `~/.local/bin/embroiderycraft`.

**An `.ai` file will not import.**
It is saved in PDF format. Open it in Illustrator and save it as SVG or EPS.

**Splitting by hoops says there are no objects.**
The design has no editable outlines. Use **Función → Reconocer
objetos/contornos** (Function → Recognise objects/outlines) or draw the shapes
again.

**The image background does not disappear completely.**
Raise the tolerance or click directly on the areas that remain in the preview:
the whole connected area of that colour is erased.

**The embroidery looks strange in the 3D view.**
The 3D view is only a simulation. Check the design in 2D and use the stitch player
to review the sequence.

---

## Uninstalling

### Windows

1. Open **Configuración → Aplicaciones → Aplicaciones instaladas** (Settings →
   Apps → Installed apps).
2. Find **EmbroideryCraft** and choose **Desinstalar** (Uninstall).
3. You can also run **`Desinstalar EmbroideryCraft.exe`** (Uninstall
   EmbroideryCraft) from the installation folder.

The program and the shortcuts are removed. Your designs saved in other folders
are not touched.

### Linux

Run `./desinstalar.sh` from the package folder, or delete
`~/.local/bin/embroiderycraft` and the launcher
`~/.local/share/applications/embroiderycraft.desktop`.

---

## Licence and credits

EmbroideryCraft is distributed under **GPL-3.0-or-later**. You can use, study,
modify and redistribute it under the same licence.

- Code and downloads: <https://github.com/edubox/EmbroideryCraft>
- Technical documentation and release notes: the `docs/` folder of the
  repository (mostly in Spanish).
- File formats: open community specifications (for example,
  [pyembroidery](https://github.com/EmbroidePy/pyembroidery), MIT).
- Bundled fonts: Noto Sans, Noto Sans Bold and Noto Serif (SIL Open Font
  License).

Thank you for embroidering with free software.
