# EmbroideryCraft — User Manual

**English** · [Español](manual.md)

**Version 1.1.0** · Licence GPL-3.0-or-later
Project: <https://github.com/edubox/EmbroideryCraft>

This manual explains, in plain words and with screenshots, how to install
EmbroideryCraft and how to use every part of the program: the start screen, the
editor, the tools, the newer windows and all the menus. You do not need to know
how to program or to speak the jargon of embroidery machines: technical terms
are explained as they appear.

> **Interface language.** The interface, messages, installer and uninstaller
> are available in Spanish and English. Choose the language in **Window →
> Language**; the program remembers your choice and follows the system language
> the first time. This manual shows the English labels exactly as they appear on
> screen.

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

1. Download `EmbroideryCraft-1.1.0-win64.zip`.
2. Right-click the ZIP and choose **Extract All…**. Extract the
   whole folder, for example to the Desktop or Downloads.
3. Open the extracted folder and run **`Instalar EmbroideryCraft.exe`**
   (Install EmbroideryCraft).
4. The installer shows the version it is going to install and the destination
   folder. You can change it with **Change…** and decide whether you
   want a desktop shortcut.

![EmbroideryCraft installer](img/en/22-instalador.png)

1. Installation folder. By default it is a user folder
   (`...\AppData\Local\Programs\EmbroideryCraft`), so administrator rights are
   not needed. **Change…** lets you choose another one.
2. **Create a desktop shortcut**:
   tick it if you want the icon on the desktop.
3. **Install**: copies the files and creates the Start menu
   shortcut.
4. **Cancel**: closes without touching anything.

5. When it finishes, the confirmation screen appears:

![Installation finished](img/en/23-instalador-listo.png)

1. **Close**: closes the installer.
2. **Open EmbroideryCraft**: starts the program right
   away.

The installer compares the package version with the one you already have
installed. If an older one exists, it updates it in the same place keeping your
settings; if it is the same, it lets you repair it.

> The installer and the uninstaller are **inside the ZIP**, next to the program.
> There is nothing else to download.

To open the program later: **Start → EmbroideryCraft**, the desktop shortcut or
the `embroiderycraft.exe` file in the installation folder.

### Linux

1. Download `EmbroideryCraft-1.1.0-linux-x86_64.tar.gz`.
2. Extract the package:
   `tar -xzf EmbroideryCraft-1.1.0-linux-x86_64.tar.gz`
3. Enter the folder and run the installer:
   `./instalar.sh`
   It installs into `~/.local` (your home folder) and creates the application
   menu launcher. It does not ask for an administrator password.
4. Open **EmbroideryCraft** from the applications menu.

If you prefer not to install anything, the `embroiderycraft` binary works
directly from the extracted folder.

---

## First launch

When you open the program, the **Start** screen appears:

![Start screen](img/en/01-comienzo.png)

1. **New design**: opens the editor with an empty canvas to start
   from scratch.
2. **Recently opened**: the last designs you opened. If
   it is the first time it will be empty; the **Open another design…** link opens the file browser.
3. **View the project on GitHub**: opens the project
   page in the browser.
4. **Version**: the version number you are using (1.1.0 in this
   manual).

From this screen you can also drag an embroidery file onto the window to open
it, or use **File → Open** once inside the editor.

### Interface language

The interface, messages, installer and uninstaller are translated. Change the
language in **Window → Language**; the program remembers it in
`%APPDATA%\EmbroideryCraft\idioma.txt` (Linux:
`~/.local/share/EmbroideryCraft/idioma.txt`) and, the first time, follows the
system language.

> **Adding a language.** Every language is a single file in `locales/`
> (`es.lang`, `en.lang`…). Copy `locales/en.lang`, translate the values, and
> open a pull request with the `.lang`, the translated manual and its own
> screenshots; see [`locales/README.md`](../../locales/README.md). No Rust code
> has to be changed.

---

## The editor at a glance

The editor window is divided into fixed areas. The next screenshot numbers them:

![The EmbroideryCraft editor](img/en/02-editor.png)

1. **Menu bar**: File, Edit, View, Design, Object, Arrange, Function, Stitch,
   Graphics, Settings, Window and Help. They are explained one by one later.
2. **Toolbar**: frequently used buttons (new, open,
   save, print, undo, redo, cut, copy, paste…), the view toggles and the zoom
   controls.
3. **Position, size and scale readout**: shows the position and size of the
   selection in millimetres, and the applied scale.
4. **New colour and outlines**: the colour that new
   objects will use and the available outline motifs.
5. **Fill motifs**: the twelve fill patterns that can be
   applied with one click.
6. **Tool column**: choose what to draw or what to
   edit. Each button can hold several tools: a **right-click** opens the group
   bar with all the variants.
7. **Canvas and hoop**: the working area. The blue square is
   the hoop limit; the grid and rulers help you measure.
8. **Object properties**: the settings of the selected
   object (colour, stitch, density, effect, position…).
9. **Status bar**: tips for the active tool, design
   measurements and pointer position in millimetres.
10. **Colorway**: thread combinations for the design. It lets you try colours
    without changing the geometry.

### The menu bar

The menus group everything that does not fit in buttons. The chapter
[The menus, one by one](#the-menus-one-by-one) goes through them completely, with
a screenshot of each one.

### The toolbar

From left to right:

- **File**: new, open, save and print.
- **Edit**: undo, redo, cut, copy, paste and duplicate.
- **View**: show/hide stitches, grid and palettes; fit the hoop to the
  window; zoom in and out.
- **Tool palettes**: enable or disable the traditional
  palette and the graphics palette in the left column.
- **Drawing controls**: when a tool is active, its options
  appear here (angle, density, mirror, etc.).
- **Utilities**: eyedropper, options, "My hoops",
  stitch player and the information button.

Buttons with a small triangle have more options: hover the pointer over them to
read their name.

### The colour and stitch row

Below the toolbar there are three strips:

1. **New colour**: the colour that will be applied to the next
   object. The first swatch is "no colour" (outline); the rest are threads from
   the palette.
2. **Outlines**: twelve decorative motifs to embroider the edge of a
   shape.
3. **Fills**: twelve fill motifs (parallel lines, checks, waves, dots,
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

- The **grid** and the **rulers** are enabled in **View**.
- The **blue square** marks the hoop configured for the design. It can be hidden
  with **View → Show hoop limit (blue guide)**).
- The **red crosshair** in the centre is the coordinate origin (0, 0).
- **Mouse wheel**: zooms in and out.
- **Middle mouse button** (or the Pan tool): pans the canvas.
- While drawing, **Shift** snaps to 1 mm steps and **Ctrl** to 10 mm steps.

### The properties panel

On the right, **Object properties** shows the data of the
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

![Selection button and variants](img/en/herramientas/01-seleccion.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Selection | Click an object; drag on empty space for the marquee; drag an object to move it; **Del** deletes it. |
| 2 | Free selection | Drag a closed stroke around the objects you want to select. |
| 3 | Select current | One click selects the object you touch, without a marquee. |
| 4 | Polygon selection | Mark vertices around the objects; close with **Enter** or on the first vertex. |
| 5 | Polyline selection | Draw a line that touches the objects; **Enter** selects everything it touched. |

With several objects selected, the options bar offers align, mirror, rotate and
group.

### Reshape and visualization

![Reshape button and variants](img/en/herramientas/02-reforma.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Reshape | Select an object and drag its control points. Double-click a span to insert a point; right-click a point to delete it. |
| 2 | Nodes | Shows the control points of the selection. |
| 3 | Bézier | Shows the curve handles. |
| 4 | Angles | Shows the stitch angle of each fill. |
| 5 | Entry | Shows the entry and exit points. |
| 6 | Stitch | Stitch-by-stitch editing: click to choose, drag to move, **Del** deletes and **Ctrl+Z** undoes. |
| 7 | Last | Keeps the last stitch of the object. |
| 8 | Omit | Skips the last stitch, useful so the tie-off does not show. |

### Zoom and pan

![Zoom button and variants](img/en/herramientas/03-zoom-pan.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Zoom | A click zooms in, a right-click zooms out and dragging a rectangle enlarges that area. |
| 2 | Pan | Drags the canvas. The middle mouse button pans with any tool. |

### Run, triple and bean

![Run button and variants](img/en/herramientas/04-corridas.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Run | Click to place points; **Enter**, double-click or right-click finishes; **Backspace** deletes the last point and **Esc** cancels. |
| 2 | Triple | Same, but each span is stitched three times (stronger). |
| 3 | Bean | Each span is stitched forward-back-forward; reinforcements and thick outlines. |

### Satin and fringe

![Satin button and variants](img/en/herramientas/05-saten-flecos.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Satin | Mark the axis of the column with clicks and press **Enter**. The width is adjusted in Properties. |
| 2 | Fringe | Mark the anchoring line; the satin goes out to the chosen side (8 mm by default). For towels and tassel edges. |

### A, B and C entries

![Entry A button and variants](img/en/herramientas/06-entradas.png)

These are three ways of building a satin column between two edges:

| # | Tool | How to use it |
|---|---|---|
| 1 | Input A | Alternates points from both edges (A-B-A-B…). |
| 2 | Input B | For curved edges, with automatic smoothing. |
| 3 | Input C | Curved edges with a central run-stitch underlay. |

### Fill

![Fill button](img/en/herramientas/07-relleno.png)

**Fill** has no variants: it is the only button in the group. Trace the
closed outline with clicks and press **Enter** or right-click to fill. The angle
and density are changed in Properties or in the **Stitch** menu.

### Angle and holes

![Angle button and variants](img/en/herramientas/08-angulo-agujeros.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Angle | Drag a line over a selected fill to set its stitch angle. |
| 2 | Hole | With a fill selected, draw the outline of the hole and press **Enter** or double-click. |
| 3 | Remove | Click inside a hole to open it again. |
| 4 | Fill | Click a fill to remove all its holes. |

### Basic shapes

![Shapes button and variants](img/en/herramientas/09-formas.png)

They are all drawn the same way: drag to mark the rectangle that contains them
(or make two clicks) and they remain as a fill, ready to change colour and
stitch. The arc is traced with three clicks.

| # | Shape | # | Shape |
|---|---|---|---|
| 1 | Polygon | 7 | Hexagon |
| 2 | Circle | 8 | Triangle |
| 3 | Ellipse | 9 | Star |
| 4 | Rectangle | 10 | Heart |
| 5 | Rounded rectangle | 11 | Cross |
| 6 | Diamond | 12 | ARC |

### Freehand

![Freehand button and variants](img/en/herramientas/10-mano-alzada.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Mano alzada abierta (Open freehand) | Drag to draw a free run. |
| 2 | Mano alzada cerrada (Closed freehand) | Drag to draw a free fill. |

### Lettering and eyedropper

![Lettering button and variants](img/en/herramientas/11-lettering.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Lettering | Click on the canvas and type the text. It is explained in [Writing with Lettering](#writing-with-lettering). |
| 2 | Cuentagotas (Eyedropper) | Takes the colour of an object to use it as the new colour. |

### Teams, monogram, eyelet and base

![Teams button and variants](img/en/herramientas/12-equipos.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Teams | Click on the canvas and type the names, one per line; it creates one text object per name. |
| 2 | Monogram | Initials template with a frame and ornaments. |
| 3 | Buttonhole | Generates an embroidered eyelet (piercing with satin tie-off). |
| 4 | Base | Base stitch layer (laydown) to fix the fabric before the fill. |

### Offsets, borders and blend

![Offset button and variants](img/en/herramientas/13-desfases.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Offset | Creates an outline parallel to the shape, at the given distance. |
| 2 | Outline | Several offset rings around a fill. |
| 3 | Open | Offset of an open line. |
| 4 | Border | Adds a decorative border. |
| 5 | Blend | Interpolates several shapes between two outlines (multi blend). |

### Automation

![Automation button and variants](img/en/herramientas/14-automatizacion.png)

| # | Tool | How to use it |
|---|---|---|
| 1 | Auto | Opens automatic digitizing of an image. |
| 2 | Envelope | Warps a text or group along a curve. |
| 3 | Shape | Shaping: push, pull and smooth the points of the selection. |
| 4 | Mirror | Mirror fusion of the selection. |

---

## Stitch types and their settings

Each object has a **stitch type** that is chosen when it is created and can be
changed later in Properties. The usual settings are:

- **Density / spacing**: separation between passes. Less
  separation = more thread and more body; more separation = lighter embroidery.
- **Angle**: direction of the fill passes.
- **Compensation**: corrects the thread "pinch" when turning at
  corners.
- **Underlay**: base stitch under the fill, so the fabric does not sink.
- **Entry/exit**: where the object starts and ends.
- **Repetitions**: how many times the same object is stitched.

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
  are in **Stitch → Effects**.
- **Appliqué**, **Cross stitch** and **FSL lace** are chosen in **Properties... → Effect → Type:**.

The **Intensity:** field changes the size of the effect. To remove an
effect: **Stitch → Effects → Remove effect**.

### Appliqué

It fills the shape leaving a margin to place and stitch a piece of fabric. It is
the stitch of names and badges with overlaid fabric. The intensity is the margin
(in millimetres). Typical flow:

1. Draw or import the shape.
2. In Properties choose **Effect → Appliqué**.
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

The **Fringe** object creates a satin strip with fringe to one side. In
Properties you adjust the length, separation and style. These objects are
stitched first; the production sheet
(**File → Save production sheet**)
reminds you of the steps.

### Sequins

It fills a shape with simulated sequin discs (satin ring and central tack). It is
enabled from **Graphics → Sequins** and the diameter,
separation and flipping are adjusted in Properties.

---

## Creating a design step by step

1. **File → New design**, or the **New design** button
   on the Start screen.
2. Choose the hoop in **Design → Auto hoop...** or in
   **My hoops**. The blue square on the canvas shows the
   available area.
3. Select a shape tool (for example **Circle**, Circle) and drag on the canvas.
4. Change the colour in the **New color:** row and choose a
   **Fill**.
5. Adjust angle and density in the Properties panel.
6. Add more objects: letters, shapes, lines.
7. Order the sewing in **Object → Sequence → Stitch order**.
8. Check the result in **View → 3D view (garment)**…).
9. Save the project with **File → Save** and export the
   machine file with **File → Export machine file...**.

Tip: work with **Shift** to move in 1 mm steps and **Ctrl** for 10 mm steps.
**Ctrl+Z** undoes up to 100 steps.

---

## Object properties

The right panel shows, depending on the object:

- **Position and size**: X, Y, width, height and scale. Exact
  values can be typed.
- **Color**: thread of the object and outline colour.
- **Stitch type**: run, satin, fill, fringe, sequins, text…
- **Density / spacing**, **angle**, **compensation** and **Underlay**.
- **Effect**: type and intensity (Appliqué, Cross stitch and FSL are
  here).
- **Fill and outline motif**.
- **Repetitions** and **skip last stitch**.
- **Lock**: prevents moving or editing the object without unlocking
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
5. For fine adjustments open **Design → Create letter...**
   or **Settings → Manage refined letters...**, where manual *kerning* pairs can be added.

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

1. Open **Graphics → Import vector (SVG, EPS, AI)...**…).
2. Choose the file. The following are supported:
   - **SVG**.
   - Classic **EPS/PS**.
   - Classic **AI** (the one Illustrator saves as PostScript).
3. Accept. The shapes appear centred on the canvas, selected.

![Design imported from an SVG](img/en/15-importar-vectorial.png)

1. Objects created from the vector, already selected.
2. Design object counter.
3. Properties of the selection.
4. Selection options (mirror, rotate).

The open dialog is the usual system one:

![Dialog to choose the vector file](img/en/16-dialogo-vectorial.png)

1. **Name**: chosen file.
2. **Type**: vector format filter.
3. **Open**.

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

1. **Graphics → Auto digitize (PNG, JPG, WebP)...**…).
2. Click **Choose image...** and open the file.
3. The preview shows the image. The colour squares are the background that will
   be discarded.
4. Adjust the tolerance and, if needed, **click on an area of the preview**: the
   **whole connected area of that same colour** is erased (with the set
   tolerance). It is the quick way to remove an irregular background.
5. Click **Trace as fills**.

![Automatic digitizing](img/en/21-digitizacion-auto.png)

1. **Choose image...** / **Remove**: loads or discards the
   image.
2. **Remove background (from edges)**):
   removes the background touching the edge.
3. **Background tolerance**: how similar a colour is to the
   background to be erased.
4. **Manual cuts**: **Undo last** and
   **Reset cuts**.
5. **Design width**: final size in millimetres.
6. **White threshold**: what is considered white (useful in
   scans).
7. **Keep inner holes**: keeps the holes in the
   drawing.
8. **Trace as fills** / **Close**.

Tips:

- Start with a low tolerance (10–24) and raise it only if background remains.
- The **minimum area** discards small stains; the
  **simplification** smooths jagged edges.
- Each erase click can be undone; **Reset cuts** returns to the initial
  state.

---

## 3D garment view

It is used to see the embroidery on a fabric before stitching it.

1. Open **View → 3D view (garment)**…).
2. Choose the garment and rotate the view with the mouse.

![3D view](img/en/17-vista3d.png)

1. **Garment**: Flat fabric, T-shirt or Towel.
2. **Show garment** and **Rotate only**: hides the
   garment to see only the embroidery, or makes it turn slowly.
3. **Thread volume**: apparent thickness of the thread.
4. **Zoom** and **Center view**.
5. **3D area**: drag to rotate and use the wheel to zoom in.
6. Count of stitches being shown.

The 3D view is an appearance simulation, it does not change the design. Closing
the window returns to the 2D canvas without modifying anything.

---

## Splitting into multiple hoops

When a design does not fit in the machine's hoop, it is split into pieces that do
fit, with an overlap margin to align the seam.

1. Select the objects you want to split (or everything with **Ctrl+A**).
2. Open **File → Split across hoops**.
3. Set the hoop, the overlap and the name pattern.
4. Click **Calculate pieces**.
5. Review the preview and click **Create tabs** to open each
   piece as a grouped tab, or **Export pieces...** to save the
   files.

![Split into multiple hoops](img/en/18-dividir-bastidores.png)

1. **Hoop**: machine width × height. **Use the canvas** takes the hoop of the
   current design.
2. **Overlap between pieces**: how much the pieces overlap
   to stitch them aligned.
3. **Names**: pattern with the labels `{name}`, `{row}`, `{col}`,
   `{n}` and `{date}`.
4. **Calculate pieces**, **Create tabs**, **Export pieces...**.
5. Summary: number of pieces, columns and rows.
6. Preview with each piece numbered (1-1, 1-2…).

If the design has no editable objects (for example, an imported embroidery
without outlines), the program warns that there is nothing to split; in that case
you must use **Function → Recognize objects/outlines** or draw the shapes.

---

## Batch conversion

It converts many files at once, with automatic names and optional splitting by
hoop.

1. Open **File → Batch conversion**.
2. Add files or a whole folder.
3. Choose the output folder, the format and the name pattern.
4. Click **Convert**. The status bar shows the progress and the
   result.

![Batch conversion](img/en/20-conversion-lotes.png)

1. **Add files...**: selects one or several files.
2. **Add folder...**: adds all the embroideries in a folder.
3. **Output folder...**: where the results are saved.
4. **Format** and **Names**: destination format and file name
   template. The available labels are `{name}`, `{n}`, `{nn}`, `{row}`,
   `{col}`, `{format}` and `{date}`.
5. **Convert**.

If you tick **Split by hoop**, each file is split as in the
previous chapter and all the pieces are generated.

---

## Tabs and work groups

The editor can have several documents open at the same time, each in a tab. Tabs
can be organised in **groups** and the window can be split to see two documents
at once.

![Tabs of several documents](img/en/19-pestanas-grupos.png)

- Each tab shows the document name.
- **Right-click a tab → Tab group** assigns that tab to one of
  the five groups (a coloured dot identifies it).
- **Window → New tab group...** puts the active
  tab in the first free group.
- **Window → Move to tab group → Group 1–5** moves the active tab; **Remove from group** takes it out of all of them.
- **Window → Split window** (or **View → Split the window into two views**)
  shows two views side by side.
- **Window → Remove tiling** returns to the single
  view.

![Window → Move to tab group and its submenu](img/en/24-menu-ventana-grupos.png)

In the figure, **Split window** is available and **Remove tiling** appears
in grey: each entry is enabled only when the window is in the opposite state. In
the submenu, **Remove from group** is enabled only if the tab already belongs to
one.

When creating pieces with **Split across hoops**, the pieces open as
tabs inside a group, so they can be stitched in order.

---

## Saving, exporting and sending

### Saving the project

**File → Save** and **Save as...** save the
project with the editable objects, the colorways and the settings. It is the file
you keep working with.

### Exporting the embroidery

**File → Export machine file...** saves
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
image: in **Import graphic** or in **Auto digitize**, choose the `.EMB` and EmbroideryCraft
extracts the design simulation (for example, 256 × 256 px) to trace over or
digitize again. If you need the original stitches, export them as **DST** from
the program that created the file and open them here; DST is the default working
format.

### Other outputs

- **Generate outputs...**: creates PNG, SVG and DST in a folder,
  with the design name.
- **Export for Caydo (PES + DST + EXP)...**…): copies the three formats to a folder with short uppercase names, so the
  machine can pick the best one. The CE01 has no cable connection: copy that
  folder to the USB drive and plug it into the machine.
- **Export design as vector**: saves an SVG.
- **Capture design as bitmap**: saves a PNG with
  the current view.
- **Save production sheet**: text with the sewing
  instructions (especially for fringe).

### Sending to the machine

- **File → Send to machine (Stitch Manager)**…): serial port, TCP/LAN, watched folder or simulator
  connection. It is configured in **Settings → Hardware Setup (machine connections)...**…).
- **File → Send to queue...**: adds the job to a queue
  that sends pending jobs in order to one or several machines.

---

## The menus, one by one

> EmbroideryCraft shows the complete menus of a professional editor. All the
> elements described here perform a real action; the formats and functions that
> are not yet imported are indicated in their own sections.

### File
![File menu](img/en/03-menu-archivo.png)

| Item | What it does |
|---|---|
| New design | Opens an empty canvas. |
| New from template | Catalogue of template drawings to start from. |
| Open | Opens an embroidery (DST, EXP, PES, PEC, JEF, VP3, XXX, HUS, SEW, PCS, U01, SHV, JPX). |
| Open recent | Latest designs; includes "Load sample design". |
| Close / Close all | Closes the active document or all of them. |
| Save / Save as... | Saves the editable project. |
| Save as template | Saves the design as a template (monogram, team…). |
| Print / Print preview | Opens the print view. |
| Import embroidery... | Same as Open, meant to bring an embroidery into another. |
| Import graphic | Adds a reference image (PNG, JPG, WebP) or the preview of an `.EMB`. |
| Export machine file... | Saves in the machine format. |
| Generate outputs... | PNG + SVG + DST in a folder. |
| Export for Caydo (PES + DST + EXP)... | Three formats for the USB drive folder. |
| Split across hoops | Splits the design into pieces. |
| Batch conversion | Converts many files at once. |
| Send to machine (Stitch Manager) | Sends over serial, network or folder. |
| Send to queue... | Adds the job to the sending queue. |
| Export design as vector | Saves an SVG. |
| Capture design as bitmap | Saves a PNG. |
| Save production sheet | Sewing instructions in text. |
| Design properties... | Summarises size, stitches, jumps and colours. |
| Exit | Closes the program. |

### Edit
![Edit menu](img/en/04-menu-editar.png)

| Item | What it does |
|---|---|
| Undo / Redo | Reverts or repeats the last change (100 steps). |
| Cut / Copy / Paste | Normal clipboard. |
| Paste after selected | Pastes the object just behind the current one. |
| Paste special | Paste variants (in place, centred…). |
| Duplicate / Duplicate with offset | Copies the selection. |
| Delete | Removes the selection. |
| Select all / Deselect all | Everything or nothing. |
| Select by color | Selects the objects of the same thread. |
| Select by stitch type | Groups by run, satin, fill… |
| Close shape | Closes an open outline. |
| Invert | Inverts the direction of the shape. |
| Smooth curves | Reduces angular vertices. |
| Transform | Move, scale, rotate and skew with values. |
| Envelope | Warps the selection with a curve. |
| Show | Filters which layers are visible. |
| Zoom / Pan | Navigation. |
| Previous view | Returns to the previous view. |

### View
![View menu](img/en/05-menu-ver.png)

| Item | What it does |
|---|---|
| Zoom + / Zoom − / Zoom 100 % | Zoom levels. |
| Fit to window | Fits the whole design. |
| Zoom to selection / to hoop | Frames the selection or the hoop. |
| Pan | Pan mode. |
| Show grid | Background grid. |
| Show hoop limit (blue guide) | Blue hoop square. |
| Show rulers and guides | Rulers and guide lines. |
| Show stitches | Real stitches of the embroidery. |
| Show nodes / Angles / entry-exit | Control layers. |
| Show sewing order and direction | Stitching sequence. |
| Stitch order | Opens the sequence window. |
| Show outlines / Needle points / connectors / functions / Repeats | Display layers. |
| Import graphic | Reference image. |
| Show vectors / Fade background / Show product / Show bling / Flip sequins | Appearance options. |
| Snap / Units | Snapping grid and units (mm, inches). |
| TrueView | Thick thread with shadow. |
| Split the window into two views | Two canvases at once. |
| 3D view (garment)… | Simulation on a garment. |
| Stitch player | Plays the embroidery step by step. |
| Refresh display | Redraws the window. |

### Design
![Design menu](img/en/06-menu-diseno.png)

| Item | What it does |
|---|---|
| Design properties... | General design data. |
| Select machine format... | Default export format. |
| Machine format settings... | Fine settings of the format. |
| Auto fabric... | Chooses the fabric and adapts the density. |
| Auto hoop... | Fits the hoop to the design size. |
| Background and display colors... | Fabric and interface colour. |
| Automatic start and end | Automatic tie-offs and entries. |
| Remove small stitches | Cleans leftover stitches. |
| Repeats | Design repetition pattern. |
| Make current properties / Apply current properties | Copies settings between objects. |
| Apply style | Applies a saved style. |
| Create motif... | Creates a fill or outline motif. |
| Create program split... | Splits a long design into stops. |
| Create letter... | Turns a drawing into a letter. |
| Envelope for lettering... | Text on a curve. |
| Edit text curve... | Adjusts the text curve. |
| Straighten text | Removes the deformation. |
| Fill with text (image)… | Text that fills a shape. |
| Brush shaping... | Warps with a brush. |
| Update kerning... | Adjusts the space between letters. |
| Create sequin shape/tack… | Prepares sequins. |
| Colorway | Manages thread combinations. |
| Threads | Palette editor. |
| Background... | Fabric colour and texture. |

### Object
![Object menu](img/en/07-menu-objeto.png)

| Item | What it does |
|---|---|
| Properties... | Opens the object settings. |
| Color | Changes the object thread. |
| Bring to front / Send to back / Bring forward / Send backward | Layer order. |
| Group / Ungroup | Groups or separates objects. |
| Lock / Unlock all | Protects objects from changes. |
| Branching / Redwork | Branching line styles. |
| Apply nearest join | Joins nearby strokes. |
| Break apart | Separates a compound object. |
| Sequence | Sewing order. |
| Align / Space evenly / Same size | Organisation. |
| Shape | Outline shaping. |
| Remove overlaps | Cleans crossings between objects. |
| Penetrations / Drill holes | Adds or removes piercings. |
| Convert to | Changes the object type. |
| Reverse direction | Changes the stitch direction. |

### Arrange

![Arrange menu](img/en/08-menu-organizar.png)

| Item | What it does |
|---|---|
| Align | Aligns several objects (left, centre, right, top, middle, bottom). |
| Distribute | Spreads the space between objects. |
| Space evenly | Equal gaps. |
| Same size | Matches width, height or both. |
| Bring to front / Send to back / Bring forward / Send backward | Layer order. |
| Group / Ungroup | Object group. |
| Lock / Unlock all | Protection. |
| Mirror horizontally / Vertical | Mirrors the selection. |
| Mirror merge | Mirrors and joins the strokes that match. |
| Rotate 90° ↶ / ↷ | Quick rotation. |
| Tilt +15° / −15° | Quick skew. |
| Transform with values | Move, scale, rotate and skew with numbers. |

### Function
![Function menu](img/en/09-menu-funcion.png)

| Item | What it does |
|---|---|
| Insert stop | Stops the machine at that point (colour change or application). |
| Insert tie-off | Reinforces the start or the end. |
| Insert trim | Orders the thread to be cut. |
| Insert empty stitch / empty jump | Adds a stitch or a jump without sewing. |
| Insert function / Delete function / Edit function | Manages functions between stitches. |
| Generate stitches | Recompiles the objects into stitches. |
| Stitch edit selection | Enables stitch-by-stitch editing. |
| Restore generated stitches | Discards manual stitch changes. |
| Process stitches... | Cleans and optimises the sequence. |
| Recognize objects/outlines | Turns stitches into editable objects. |
| Split object | Splits an object in two. |
| Penetrations / Drill holes | Piercings and holes. |

### Stitch
![Stitch menu](img/en/10-menu-puntada.png)

| Item | What it does |
|---|---|
| Stitch type | Changes run, satin, fill, fringe… |
| Stitch angle | Sets the angle of the passes. |
| Density... | Separation between passes. |
| Automatic underlay | Automatic base stitch. |
| Compensation... | Corrects corners and turns. |
| Holes | Adds, removes or fills holes. |
| Offsets | Parallel outlines. |
| Monograms and teams | Special texts. |
| Effects | E-stitch, Florentine, Irregular, Liquid, Flex division and remove effect. |
| Motifs | Stitch, fill and outline motifs. |
| Remove small stitches | Cleans stitches below a threshold. |
| Generate stitches | Recompiles the design. |

### Graphics
![Graphics menu](img/en/11-menu-graficos.png)

| Item | What it does |
|---|---|
| Auto digitize (PNG, JPG, WebP)... | Image → fills. |
| Import graphic | Reference image. |
| Import vector (SVG, EPS, AI)... | Vector drawing → editable objects. |
| Scan graphic | Scanner as source. |
| Instant smart design / Smart design | Vectorization with settings. |
| Keep graphic objects | Keeps the objects when reimporting. |
| Color matching method | How the thread is assigned to each colour. |
| Prepare bitmap colors / Crop bitmap / Remove crop / Finish crop | Image retouching. |
| Auto trace to vectors (PNG, JPG, WebP)... | Traces vector outlines. |
| Fit bitmap | Image position and size. |
| Photo-stitch (portrait)… | 2–8 colour portraits. |
| Photo Flash | Photographic effect. |
| Add bitmap colors | Adds colours to the palette. |
| Sequins | Sequin fill. |

### Settings
![Settings menu](img/en/12-menu-configuracion.png)

| Item | What it does |
|---|---|
| Hardware Setup (machine connections)… | Ports, network and sending folders. |
| Options | General preferences. |
| Manage thread charts... | Thread palettes. |
| Manage automatic fabrics... | Fabric catalogue. |
| Manage styles | Saved styles. |
| My hoops | Hoop sizes. |
| Repeats | Repetition patterns. |
| Export format... | Default format. |
| Manage motifs... | Fill and outline motifs. |
| Manage refined letters... | Fonts and kerning. |
| Manage sequin shapes/tacks… | Sequin catalogue. |
| Manage alphabets | Lettering alphabets. |
| Convert TrueType font | Turns a font into embroidery letters. |
| Connection Manager setup… | Multiple connections. |
| Bling machine settings... | Rhinestone machines. |
| Calibrate screen | Monitor scale adjustment. |
| Scanner settings | Scanner. |
| Machine runtime... | Execution on the machine. |

### Window
![Window menu](img/en/13-menu-ventana.png)

| Item | What it does |
|---|---|
| Object properties | Shows or hides the right panel. |
| Color-object list | List of objects by colour. |
| Threads | Thread palette. |
| Embroidery clipart | Drawing library. |
| New tab group... | Puts the active tab in the first free group (maximum five). |
| Move to tab group | Submenu with Group 1–5 and Remove from group for the active tab. |
| Split window / Remove tiling | Two views of the same document or a single one. |
| Theme | Light or dark. |
| Toolbars | Shows or hides bars and groups. |
| Dockers | Dockable panels. |
| Lettering kiosk | Full-screen lettering view. |
| More windows | Additional windows. |

Tab groups and tiling are explained in detail in
[Tabs and work groups](#tabs-and-work-groups); the screenshot of the **Move to tab group** submenu is there.

### Help
![Help menu](img/en/14-menu-ayuda.png)

| Item | What it does |
|---|---|
| Help topics | Built-in help. |
| Documentation (GitHub) | Opens the project documentation. |
| Load sample design | Loads a demo design. |
| Check for updates | Checks whether a new version exists. |
| About EmbroideryCraft | Version, licence and credits. |

---

## Shortcuts and gestures

| Action | How |
|---|---|
| Undo / Redo | `Ctrl+Z` / `Ctrl+Y` |
| Cut / Copy / Paste | `Ctrl+X` / `Ctrl+C` / `Ctrl+V` |
| Select all / Deselect | `Ctrl+A` / `Esc` |
| Delete selection | `Del` |
| Move in 1 mm steps | Hold `Shift` while dragging |
| Move in 10 mm steps | Hold `Ctrl` while dragging |
| Zoom in / out | Mouse wheel |
| Pan the canvas | Middle mouse button, or the Pan tool |
| Finish a shape or line | `Enter`, double-click or right-click |
| Cancel the current drawing | `Esc` |
| Delete the last point | `Backspace` |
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
The design has no editable outlines. Use **Function → Recognize objects/outlines** or draw the shapes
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

1. Open **Settings → Apps → Installed apps**.
2. Find **EmbroideryCraft** and choose **Uninstall**.
3. You can also run **`Desinstalar EmbroideryCraft.exe`** from the installation
   folder.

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
