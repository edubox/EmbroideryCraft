# EmbroideryCraft

**English** · [Español](README.es.md)

**Open source embroidery editor and viewer**, written in Rust with
[egui](https://github.com/emilk/egui).

[![License: GPL v3 or later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

EmbroideryCraft is a desktop application to **digitize, edit and preview
embroidery designs**. It works in millimetres with the Y axis pointing up,
compiles editable objects into real stitches, and exports to the formats used by
home and industrial embroidery machines.

![EmbroideryCraft start screen](docs/screenshots/comienzo-en.png)

## Features

### Digitizing

- **Running**, **triple** and **bean** stitches (forward-back-forward).
- Line **satin** and satin columns with **A, B and C** entries (smoothed edges
  and a central underlay).
- **Fill** with configurable angle and density.
- Closed shapes: polygon, circle, ellipse, rectangle, diamond, hexagon and
  three-click arc.
- **Lettering with real TTF/OTF fonts**: accents, ñ, lowercase, digits and
  multiple lines. Three free fonts are bundled (Noto Sans, Noto Sans Bold and
  Noto Serif) and the **fonts installed on the system** are used too, with a
  search field in the picker and on-demand loading. The **Refined letters**
  window adjusts font, height, letter spacing, baseline and satin lettering as a
  block, and lets you add manual **kerning** pairs in mm.
- **Automatic digitizing** of PNG/JPG/WebP with background removal and
  **photo-stitch**: 2–8 colour portraits (or greyscale) with variable density,
  denser in the shadows and more open in the highlights.
- **Special fills**: **appliqué**, **cross stitch** and **FSL lace** (free
  standing lace) replace the normal fill without losing the editable geometry,
  with adjustable intensity.
- **Vector import** of **SVG**, **EPS** and classic **AI**: each shape becomes
  an editable fill or run, with holes detected by nesting and the nearest thread
  from the palette.
- **Full tutorial** in [`docs/tutorial.md`](docs/tutorial.md) (in Spanish) and
  [`docs/tutorial.pdf`](docs/tutorial.pdf), and a **user manual** with
  screenshots and figures for every tool group in
  [`docs/manual/manual.en.md`](docs/manual/manual.en.md) /
  [`docs/manual/manual-en.pdf`](docs/manual/manual-en.pdf) (English) and
  [`docs/manual/manual.md`](docs/manual/manual.md) /
  [`docs/manual/manual.pdf`](docs/manual/manual.pdf) (Spanish).
- **Reshape**: drag control points, double-click a span to insert a point and
  right-click a point to delete it.
- **Free, polygon and polyline selection**, freehand shapes, stitch angle and
  view layers for nodes/angles/entry-exit.
- Complete catalogue of tools and their state in
  [`docs/paleta-completa.md`](docs/paleta-completa.md) (in Spanish).
- Palettes of **12 outline motifs** and **12 fill motifs** applied when the
  stitches are compiled, with a motif manager that applies to the selection or
  sets the value for new objects.
- Simulated **sequins**: fills a shape with a grid of satin-ring discs with a
  central tack, with adjustable diameter, spacing and flipping.
- Multiple **colorways** with editable threads to try colour combinations
  without touching the design.

### Automation and helpers

- **Reference graphics**: import a **PNG, JPG/JPEG or WebP** image as a bitmap
  layer under the embroidery, with adjustable opacity, size and position.
- **Smart design / vectorization**: turns a PNG, JPG/JPEG or WebP image into
  fills with their holes and the nearest thread from the palette; minimum area,
  simplification and thresholds are configurable.
- **Automatic fabrics** and **automatic hoop** based on the fabric type and the
  real size of the design.
- **Step-by-step player** with percentage, needle position and single-stitch
  advance; closing the window stops it and shows the whole design.
- **3D view (garment)**: simulates the embroidery on flat fabric, a T-shirt or a
  towel, with rotation, zoom, relief and thread volume.
- **Split into multiple hoops**: divides the design into pieces that fit the
  machine, with overlap, name pattern, preview and per-piece export.
- **Batch conversion**: converts many files at once, with output folder, format,
  automatic names and optional splitting by hoop.
- **Toolbar groups** to save workspaces (Digitize, Edit, Lettering, All or your
  own).

### Editing and viewer

- Canvas in millimetres with grid, rulers, origin crosshair, wheel zoom and
  panning.
- Single and marquee selection, move, scale, rotate 90°, skew and mirror.
- Undo/redo (100 steps), cut, copy, paste, select all and delete.
- Contextual ribbon with the active tool's options and a docker for object
  properties. Bars adapt: if a control does not fit the width, it moves to a new
  row instead of being lost.
- Status bar with contextual help for each tool and the **pointer position** in
  mm over the canvas.
- While drawing, **Shift** snaps to 1 mm steps and **Ctrl** to 10 mm steps; shapes
  show a size label while they are being created.
- Light or dark theme (`Window → Theme`); the canvas keeps the fabric colour.
- **Interface in Spanish and English** (also the messages, installer and
  uninstaller), chosen in `Window → Language`. New languages are added with a
  single `.lang` file in `locales/`, without touching Rust.
- Optional TrueView: thick thread with a displaced shadow and sheen.

### Formats

| Format | Read | Write |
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
| EMB | preview only | - |

Formats are checked against the community's open specifications (for example,
[pyembroidery](https://github.com/EmbroidePy/pyembroidery), MIT).

**EMB** is an object-based digitizing container: it stores satin, fill,
lettering, etc. and the program that created it generates the stitches when it
opens the file, so it cannot be converted to DST without reimplementing its
object model. EmbroideryCraft extracts its **preview** (`TRUEVIEW_ICON`) and
offers it in *Import graphic* and *Automatic digitizing* as an image to trace
over. The default working format is **DST**.

### Machine connection

- Sending over **serial port** (8N1, hardware handshake, 9600/38400 baud).
- Sending over **TCP/LAN**.
- **Output folder for a USB drive** (leaves the design in a folder ready to copy
  to the USB stick; the Caydo CE01 has no cable connection).
- **Export for USB drive**: `File → Export for Caydo (PES + DST + EXP)`
  generates all three formats at once with uppercase FAT 8.3 names, so the CE01
  can pick the one that best preserves colours (PES) or the most universal one
  (DST). Then copy the folder to the USB drive and plug it into the machine.
- **Simulator** to test the flow without hardware.
- Sending runs in the background with a progress bar, elapsed time and a Cancel
  button; the format configured for each connection is used.
- **Multi-machine queue**: queues the design for a connection and the queue sends
  pending jobs in order, with per-job status (Queued, Sending, Done, Error,
  Cancelled) and cancellation of the whole queue.
- Connections are configured in `Settings → Hardware Setup`.

## Lettering example

![Lettering example with accents and ñ](docs/lettering-preview.png)

## Downloads

Ready-to-try versions are published in
[**Releases**](https://github.com/edubox/EmbroideryCraft/releases):

- **Windows x64**: `EmbroideryCraft-<version>-win64.zip` — extract the ZIP and
  run `Instalar EmbroideryCraft.exe`; it includes the graphical uninstaller and
  the runtime DLLs.
- **Linux x86_64**: `EmbroideryCraft-<version>-linux-x86_64.tar.gz` — binary,
  `.desktop` launcher and `instalar.sh` / `desinstalar.sh` for `~/.local`.

## Requirements

Tested on **Windows 10/11** with the `stable-x86_64-pc-windows-gnu` toolchain.
To build you need:

- Stable [Rust](https://rustup.rs/).
- **WinLibs MinGW-w64** with `dlltool` (the one from rustup may fail with
  `raw-dylib`).
- Optional: **Mesa llvmpipe** if you work on a virtual machine without a
  compatible GPU. The DLLs (`opengl32.dll`, `libEGL.dll`, `libGLESv2.dll`,
  `libgallium_wgl.dll`, …) must be copied next to the executable.

On **Linux x86_64** you need stable Rust and the X11/Wayland, OpenGL and udev
development dependencies. On Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxinerama-dev \
  libgl1-mesa-dev libegl1-mesa-dev libudev-dev
```

The application uses wgpu, so it needs Vulkan or OpenGL drivers. On virtual
machines without a GPU, `mesa-vulkan-drivers` (lavapipe) is usually enough.

## Build and run

```powershell
$mingwbin = "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
$env:PATH = "$mingwbin;$env:USERPROFILE\.cargo\bin;$env:PATH"

cargo run --release
```

The binary ends up in `target\release\embroiderycraft.exe`.

Tests:

```powershell
cargo test --release
```

This also generates a preview of the lettering stitches (ignored test):

```powershell
cargo test --release preview_lettering -- --ignored
```

Portable package for Windows x64 (exe + runtime DLLs + licences + docs):

```powershell
.\scripts\empaquetar.ps1
```

The ZIP is written to `dist\EmbroideryCraft-<version>-win64.zip`. Use `-NoBuild`
to reuse already-compiled binaries and `-WithMesa` if you are going to run it on
a virtual machine without a compatible GPU (bundles llvmpipe). The ZIP includes
`Instalar EmbroideryCraft.exe`, `Desinstalar EmbroideryCraft.exe` and
`version.txt`; the `scripts/instalar.ps1` / `scripts/desinstalar.ps1` scripts stay
in the repository to automate installation from the command line.

On Linux:

```bash
cargo run --release
./scripts/empaquetar-linux.sh
```

It generates `dist/EmbroideryCraft-<version>-linux-x86_64.tar.gz` with the
binary, licences, documentation, icon, `.desktop` launcher and `instalar.sh` /
`desinstalar.sh` for `~/.local` (no root).

GitHub CI builds and tests on Windows (`.github/workflows/windows.yml`) and on
Ubuntu 22.04 (`.github/workflows/linux.yml`), publishes both packages as
artifacts and attaches them to the release when tagging `v*`.

Per-user installation (no administrator):

1. Extract the whole ZIP.
2. Double-click `Instalar EmbroideryCraft.exe`.
3. The installer compares the package version with the one you already have and
   offers to install, update or reinstall. You can choose the folder and create a
   desktop shortcut.
4. When it finishes you can open EmbroideryCraft directly from the same window.

It copies the files to `%LOCALAPPDATA%\Programs\EmbroideryCraft`, creates the
Start menu shortcut and registers the "Installed apps" entry. To automate from
the repository, `.\scripts\instalar.ps1 -DesktopShortcut` is still available.

To uninstall, use **Settings → Installed apps** or run
`Desinstalar EmbroideryCraft.exe` from the installed folder.
The uninstaller only removes the registered installation: running it from a
portable copy deletes nothing.

## Quick start

1. On launch the **Start** screen appears. Click **New design**.
2. Pick a tool in the left palette; the status bar explains how to use it.
3. Click on the canvas to draw. `Enter`, double-click or right-click finish the
   digitizing.
4. `File → Open…` loads a design and `File → Save as…` exports it.
5. `Help → Load sample design` opens a test flower.
6. `Settings → Hardware Setup` configures sending to the machine.

Main shortcuts: `Ctrl+Z` / `Ctrl+Y` (undo/redo), `Ctrl+X/C/V`
(cut/copy/paste), `Ctrl+A` (select all), `Del` (delete), `Esc` (cancel).

## Project layout

```
src/
├── main.rs       # Application, start screen and editor
├── design.rs     # Design model and stitch compiler
├── formats.rs    # Reading/writing DST, EXP, PES/PEC, JEF, VP3, XXX, HUS, SEW, PCS, U01, SHV, JPX
├── machine.rs    # Serial/TCP/folder/simulator connections
├── platform.rs   # Open files/URLs and print per system
├── viewer.rs     # Canvas, tools and Reshape
└── bin/
    ├── instalador.rs    # Graphical installer and updater
    ├── desinstalador.rs # Graphical uninstaller
    └── comun/           # Shared Win32 logic (registry, shortcuts, copy)
build.rs          # .exe icon and Windows version metadata
assets/
├── brand/        # Icons, logo and splash
└── fonts/        # Free TTF fonts for Lettering
docs/             # Format, tool and machine notes
```

## Project status

The current version is **1.1.0**, functional and covering the main digitizing,
editing and exporting workflow. It is under active development:

- Native project format to save editable objects.
- Manufacturer-specific protocols (generic serial/TCP are already available).
- Lettering with satin strokes and more fonts.
- Authenticode signing of the executable: an OV/EV certificate with the key in a
  token/HSM, an RFC 3161 timestamp and `signtool` integration in the packaging
  step are still missing.
- Linux package: tar.gz with a per-user installer; AppImage and .deb pending.
- Android/iOS tablet version: a future idea.

## Contributing

Issues and pull requests are welcome. Before sending changes:

```powershell
cargo fmt
cargo test --release
```

Keep `README.md`, `README.es.md`, `docs/manual/manual.md` and
`docs/manual/manual.en.md` up to date if you change visible behaviour. All
interface and tool icons are integrated. The reference of names and actions is
in [`docs/iconos.md`](docs/iconos.md) (in Spanish).

## Licence

EmbroideryCraft is distributed under the **GNU General Public License v3.0 or
later**. See [`LICENSE`](LICENSE).

Copyright (C) 2026 edubox.

- Notices for dependencies and bundled fonts are in
  [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md).
- The full list generated from `Cargo.lock` is in
  [`THIRD-PARTY-LICENSES.yaml`](THIRD-PARTY-LICENSES.yaml).

The GPL does not grant rights over the project name or logo.

## Credits

Made with [Rust](https://www.rust-lang.org/), [egui](https://github.com/emilk/egui),
[eframe](https://github.com/emilk/egui/tree/master/crates/eframe) and
[wgpu](https://wgpu.rs/). Fonts: Noto Sans/Serif (OFL), Ubuntu-Light (UFL), Hack
and emoji-icon-font (MIT).
