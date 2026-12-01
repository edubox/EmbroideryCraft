# AGENTS.md — EmbroideryCraft

Instrucciones para agentes que trabajen en este repositorio. La fuente completa
y autoritativa es **`HANDOFF.md` §0 «Reglas del proyecto»** (se conserva en
local y está en `.gitignore`; no se publica). Para el repo público, la
referencia es `README.md` / `README.es.md` y `docs/manual/manual.md` /
`manual.en.md`.

## Recordatorios que no se deben olvidar

- **Compilar y probar**: `cargo test --release` y `cargo build --release` con el
  `mingw64\bin` de WinLibs y `%USERPROFILE%\.cargo\bin` en el `PATH`. PowerShell
  devuelve `Exit code: 1` aunque los tests pasen: mirar `test result`.
- **Commits**: autor `edubox <edubox@users.noreply.github.com>`.
- **No stagear nunca** los `assets/brand/toolbox/tool-*.png` modificados ni
  `embroiderycraft-toolbox-icons.zip`.
- **Nada de rutas personales, material comercial de referencia ni marcas
  ajenas** en el repo público (`reference/` está ignorado).
- **Nombres de formato**: en archivos públicos, nombra los formatos por su
  extensión (`EMB`, `DST`, `PES`…). No uses nombres de fabricantes ni «formato
  nativo»; `EMB` se ofrece solo como vista previa.

## Idiomas

- La interfaz se traduce con un catálogo propio en `src/i18n.rs`: no hay
  dependencias. Cada idioma es un archivo `locales/<código>.lang` con formato
  `clave = valor`, donde la clave es el texto en español (estilo gettext) y las
  secciones `[grupo]` y los comentarios `#` son opcionales. `build.rs` descubre y
  valida los `.lang`, genera los catálogos y comprueba que toda clave usada con
  `t("…")`, `tf("…")` o `tn("…")` en `src/` (incluido `src/bin`) exista en
  `es.lang`.
- En el código, todo texto visible pasa por `t()`, `tf()` (sustituye `{}`) o
  `tn()` (plurales). Las rutas y las variables de entorno no se traducen. El
  respaldo es: idioma activo → inglés → español.
- El idioma se elige en **Ventana → Idioma** y se guarda en
  `%APPDATA%\EmbroideryCraft\idioma.txt` (Linux,
  `~/.local/share/EmbroideryCraft/idioma.txt`); la primera vez se detecta el del
  sistema. El instalador y el desinstalador incrustan el mismo `i18n.rs`.
- **Para añadir un idioma** basta con copiar `locales/en.lang`, traducir los
  valores y abrir una solicitud de cambio con el `.lang`, el manual traducido y
  sus **propias capturas** (carpeta `docs/manual/img/<código>/`, incluidas las
  tiras de `herramientas/`). No hay que tocar Rust. El proceso completo está en
  `locales/README.md`.
- Al cambiar un texto visible en español hay que actualizar `locales/en.lang` y
  cualquier otro catálogo; al recapturar una imagen para un idioma, actualiza
  también su manual y el PDF.

## Versiones y releases

- Subir versión: `Cargo.toml` + `Cargo.lock`, `README.md` y `README.es.md`
  («La versión actual»), `docs/manual/manual.md` / `manual.en.md` y el splash
  (`embroiderycraft-splash.svg` y `splash.png`; rótulo en 780×1688, borde
  derecho x=671, línea base y=1648). La versión se muestra desde
  `CARGO_PKG_VERSION`; no hay literales en el código.
- **Las notas de release se escriben en `docs/notas/v<versión>.md` y se
  commitean antes de etiquetar.** El fichero va en español e inglés (secciones
  `## Español` y `## English`) porque es el cuerpo público de la release. Los
  workflows de Windows y Linux las publican como cuerpo de la release
  (`body_path`); si falta el fichero, GitHub genera el changelog automático.
- **Nunca** componer el cuerpo de una release desde PowerShell con
  `Invoke-RestMethod`: una serialización accidental puede publicar rutas
  locales. Para leer el Markdown usa
  `[System.IO.File]::ReadAllText($ruta, [Text.Encoding]::UTF8)` (no
  `Get-Content -Raw`, que en PS 5.1 lee ANSI y rompe los acentos) y verifica
  después que el cuerpo no contiene `PSPath`, rutas locales ni `=>`.
- Etiquetar con `git tag -a v<versión> -m "…"` y `git push origin main v<versión>`.
  La CI crea la release con `EmbroideryCraft-<versión>-win64.zip` y
  `EmbroideryCraft-<versión>-linux-x86_64.tar.gz`.

## Manual en PDF

- `docs/manual/manual.md` se publica también como `docs/manual/manual.pdf`, y
  `docs/manual/manual.en.md` como `docs/manual/manual-en.pdf` (inglés).
  Cualquier cambio en un Markdown o en una captura de `docs/manual/img/` debe
  ir acompañado de los PDF regenerados en el mismo commit.
- Regenerar: `.\scripts\manual-pdf.ps1` (solo si hay cambios) o con `-Force`
  para forzar; `-Solo es|en` limita a un idioma. Necesita Node.js 22+ en el
  `PATH` y Microsoft Edge o Chrome; el conversor `scripts/manual-pdf.mjs` no usa
  dependencias de npm y recibe el idioma con `--lang`.
- `scripts/empaquetar.ps1` llama al generador antes de copiar `docs\`, así que
  el ZIP incluye los dos PDF junto a sus Markdown.
