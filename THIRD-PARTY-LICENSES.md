# Avisos de licencias de terceros

EmbroideryCraft se distribuye bajo la **GNU General Public License v3.0 o
posterior** (ver [`LICENSE`](LICENSE)). El código fuente correspondiente está
en <https://github.com/edubox/EmbroideryCraft>.

Este proyecto incorpora componentes de terceros que conservan sus propias
licencias. Este documento resume los avisos que debes conservar al redistribuir
el programa o sus binarios.

## Fuentes tipográficas incrustadas

Las fuentes se distribuyen sin modificar y se incrustan en el ejecutable con
`include_bytes!`. Las licencias permiten empaquetarlas con software; no se
venden por separado.

| Fuente | Uso | Licencia | Texto |
|---|---|---|---|
| Noto Sans, Noto Sans Bold, Noto Serif | Lettering | SIL Open Font License 1.1 | [`licenses/OFL-1.1-Noto.txt`](licenses/OFL-1.1-Noto.txt) |
| Ubuntu-Light | Tipografía por defecto de egui | Ubuntu Font Licence 1.0 | [`licenses/UFL-1.0.txt`](licenses/UFL-1.0.txt) |
| Noto Emoji | Tipografía por defecto de egui | SIL Open Font License 1.1 | [`licenses/epaint-default-fonts-OFL.txt`](licenses/epaint-default-fonts-OFL.txt) |
| Hack | Tipografía por defecto de egui | Licencia Hack (MIT/Expat + Bitstream Vera) | [`licenses/Hack-font-license.txt`](licenses/Hack-font-license.txt) |
| emoji-icon-font | Tipografía por defecto de egui | MIT | [`licenses/emoji-icon-font-MIT.txt`](licenses/emoji-icon-font-MIT.txt) |

## Cartas de hilos

Los CSV de `assets/threads/` alimentan la carta de hilos y el docker Hilos:

| Origen | Uso | Licencia |
|---|---|---|
| [Thread Color Match](https://threadcolormatch.com/data/) | Datos de color y códigos de Isacord, Madeira Rayon, Madeira Polyneon y Sulky Rayon | CC BY 4.0 |
| [Ink/Stitch](https://github.com/inkstitch/inkstitch) | Cartas de hilo de máquina de las que proceden los datos | GPL-3.0 |

Atribución: «Thread Color Match» con enlace a <https://threadcolormatch.com/>.
Los códigos y nombres comerciales pertenecen a sus fabricantes; los colores en
pantalla son aproximados. Detalles y formato en
[`assets/threads/README.md`](assets/threads/README.md).

## Dependencias de Rust

La lista completa de paquetes y los textos de licencia están en
[`THIRD-PARTY-LICENSES.yaml`](THIRD-PARTY-LICENSES.yaml). Se genera con:

```powershell
cargo install cargo-bundle-licenses --locked
cargo bundle-licenses --format yaml --output THIRD-PARTY-LICENSES.yaml --prefer MIT,Apache-2.0
```

Resumen de los casos que requieren atención especial:

| Componente | Licencia | Notas |
|---|---|---|
| `serialport` | MPL-2.0 | No se ha modificado; los archivos de serialport siguen bajo MPL. Texto: [`licenses/MPL-2.0.txt`](licenses/MPL-2.0.txt) |
| `ab_glyph`, `wgpu` y familia | Apache-2.0 | Compatible con GPLv3. Texto: [`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt) |
| `clipboard-win`, `error-code` | BSL-1.0 | Texto: [`licenses/BSL-1.0.txt`](licenses/BSL-1.0.txt) |
| `hexf-parse` | CC0-1.0 | Texto: [`licenses/CC0-1.0.txt`](licenses/CC0-1.0.txt) |
| Datos y crates de ICU/Unicode | Unicode-3.0 | Texto: [`licenses/Unicode-3.0.txt`](licenses/Unicode-3.0.txt) |
| Resto de crates | MIT / Apache-2.0 / BSD / ISC / Zlib / Unlicense / 0BSD | Textos en el YAML; texto MIT genérico en [`licenses/MIT.txt`](licenses/MIT.txt) |

`epaint_default_fonts` aparece como `text: NOT FOUND` en el YAML porque sus
licencias están en el subdirectorio `fonts/` del crate; quedan cubiertas por la
tabla de fuentes de arriba.

## Mesa, MinGW y sistema

Si distribuyes un ZIP portable con las DLLs de **Mesa llvmpipe**
(`opengl32.dll`, `libgallium_wgl.dll`, `libEGL.dll`, `libGLESv2.dll`, etc.),
incluye también su licencia MIT. Mesa se distribuye como componente separado
del programa.

Si incluyes el runtime de **MinGW/GCC** (`libgcc_s_*.dll`,
`libwinpthread-1.dll`, etc.), se aplica la GPL de GCC con la *GCC Runtime
Library Exception*. Windows y sus DLLs del sistema no se redistribuyen.

## Marcas

La GPL no concede derechos sobre el nombre ni el logotipo de EmbroideryCraft.
Esos derechos siguen perteneciendo a sus titulares.