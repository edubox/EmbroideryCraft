# Notas técnicas — Formatos de bordado (F2)

Fuentes: decoders/writers de pyembroidery (EmbroidePy/pyembroidery, MIT) verificados
el 2026-11-24. Unidades: **0.1 mm** en todos los formatos salvo indicación.

Convención de nuestro modelo (`design.rs`): coordenadas absolutas en mm con **Y hacia
arriba**. El color es implícito: una puntada con `color` distinto a la anterior = cambio
de color; `jump: true` = desplazamiento sin puntada.

pyembroidery guarda internamente **Y hacia abajo** y por eso invierte el eje al leer y
escribir (su Y interna = −nuestra Y). Nuestros lectores/escritores trabajan directamente
con Y hacia arriba y deshacen ese giro según lo que guarde cada formato:

- **Y hacia arriba en el archivo** (se copian sin cambio): DST, EXP, JEF, XXX, SEW,
  PCS/PCQ/PCD, HUS.
- **Y hacia abajo en el archivo** (se niegan): PEC/PES, U01, SHV y las posiciones
  absolutas de VP3.
- VP3 mezcla ambas convenciones: centro y posición inicial del bloque van con Y
  invertida, mientras que los deltas de puntada usan Y hacia abajo (como la Y interna de
  pyembroidery). El lector reconstruye la ruta en esa convención y luego la voltea entera
  (`negate_y`); el escritor hace lo contrario.

Tests de bytes por formato (`orientacion_formatos_restantes`), ida/vuelta
(`orientacion_caydo_ida_y_vuelta`) y SHV (`shv_invierte_la_y_del_archivo`).

---

## DST (Tajima) — lectura ✅ / escritura 🔵

- Cabecera ASCII de 512 B con campos `LA:`(nombre, 8 car. útiles) `ST:`(puntadas)
  `CO:`(cambios de color) `+X -X +Y -Y`(extremos) `AX AY`(última posición)
  `MX MY`(saltos máx.) `PD`(6 chars). Tras el último campo: byte `0x1A` y relleno
  con espacios (0x20) hasta 512.
- Registros de 3 bytes `(b0, b1, b2)`, deltas ternarios por eje:
  - X: b0: ±1(0x01/0x02) ±9(0x04/0x08); b1: ±3(0x01/0x02) ±27(0x04/0x08);
    b2: ±81(0x04/0x08).
  - Y: b0: ±1(0x80/0x40) ±9(0x20/0x10); b1: ±3(0x80/0x40) ±27(0x20/0x10);
    b2: ±81(0x20/0x10).
- Control (b2): `0x03` puntada, `0x83` salto, `0xC3` cambio de color, `0xF3` fin.
- Fin real: `00 00 F3`  y a menudo `0x1A` final.
- Escritura (DstWriter): cabecera `LA:%-16s\r ST:%7d\r CO:%3d\r +X:%5d\r -X:%5d\r
  +Y:%5d\r -Y:%5d\r AX:+%5d\r AY:+%5d\r MX:+%5d\r MY:+%5d\r PD:%6s\r` + 0x1A + espacios.
  Codificador: começando por las magnitudes grandes (81→27→9→3→1), bits espejo del
  lector (p.ej. y>40 → b2+=0x20, y-=81; … y>0 → b0+=0x80). **OJO: sin flip de Y**
  (el flip `y=-y` de pyembroidery es porque su Y interna es hacia abajo; la nuestra
  ya es hacia arriba). Rango máx. por registro ±121 → partir deltas mayores.
- Cambios de color: registro `00 00 C3`. Fin: `00 00 F3` + byte `0x1A`.

## EXP (Melco) — lectura 🔵 / escritura 🔵

Sin cabecera. Registros de 2 bytes `(b0, b1)`:
- `b0 != 0x80`: puntada normal. `dx = signed8(b0)`, `dy = signed8(b1)`. EXP guarda
  **Y hacia arriba**, como nuestro modelo; pyembroidery lo niega porque su Y interna
  va hacia abajo.
- `b0 == 0x80`: control; a continuación otros 2 bytes `(x, y)` con el mismo signo:
  - `b1 == 0x04` salto; `b1 == 0x01` cambio de color (x,y suelen ser 0);
    `b1 == 0x80` trim; `b1 == 0x02` puntada (raro).
- Fin: el archivo termina en EOF; `ExpWriter` no emite registro de fin.
- Escritura: `delta_x = dx & 0xFF`, `delta_y = dy & 0xFF` (Y sin invertir).
  Rango ±127; partir saltos mayores.

## JEF (Janome) — lectura 🔵 / escritura 🔵

- Cabecera: `int32le` offset del bloque de puntadas; `skip 20`; `int32le` nº colores;
  `skip 88` → colores en offset 116: un `int32le` por color (índice 1-based en la
  carta de hilos Janome; no guardan RGB).
- Saltar a `stitch_offset`. Registros:
  - 2 bytes `(b0, b1)` con `b0 != 0x80`: puntada. `dx = signed8(b0)`, `dy = signed8(b1)`
    (el archivo guarda Y hacia arriba; pyembroidery negaría `b1`).
  - `b0 == 0x80`: `ctrl = b1`; leer 2 bytes más `(x, y)`:
    `0x02` salto, `0x01` cambio de color, `0x10` fin (el reader lee x,y y corta).
- Escritura: cabecera con offset = 116 + 4·n_colores, colores `int32le(i+1)`,
  registros: normal `(dx & 0xFF, dy & 0xFF)`, salto `80 02 dx dy`,
  color `80 01 00 00`, fin `80 10 00 00`. Rango ±127 → partir.

## PES (Brother) — lectura 🔵 / escritura 🔵

- Magic ASCII 8 B `#PESxxxx` (v1 = `#PES0001`). A partir de v2 el header crece,
  pero **siempre** hay un `int32le` en bytes 8-12 con la posición del bloque PEC.
- Lectura: `seek(pec_offset)` → `read_pec` (ver abajo). Los headers v4+ llevan
  metadata (nombre, autor…) y v5+ hilos, pero se puede ignorar y leer solo PEC.
- Escritura v1 "truncated": `#PES0001` + `int32le(22)` + 10 bytes 0x00 (total 22)
  + bloque PEC **sin** el magic `#PEC0001`.

### Bloque PEC (usado por PES y por archivos .PEC sueltos)

Cabecera exacta de **512 bytes**:
1. `LA:%-16s\r` con `name[:8]` (20 B).
2. 12 espacios + `0xFF 0x00` (14 B → 34).
3. `int8` stride del icono (48/8 = 6), `int8` altura del icono (38) (→ 36).
4. 12 espacios (→ 48).
5. `int8` cambios de color (n-1) + n bytes de índice de color (carta PEC de 65).
6. Espacios hasta 512 (writer: `range(count, 463)`).

Bloque de puntadas (tras la cabecera):
1. 2 bytes 0x00 + `int24le` longitud del bloque (parcheado luego) + `0x31 0xFF 0xF0`.
2. `int16le` ancho, `int16le` alto, `int16le` 0x1E0, `int16le` 0x1B0.
3. Datos de puntadas codificados así:
   - Par `(v1, v2)`:
     - `v1==0xFF && v2==0x00` → FIN.
     - `v1==0xFE && v2==0xB0` → cambio de color: saltar 1 byte (0x02/0x01 alternante).
   - X: si `v1 & 0x80`: largo — flags en v1 (0x10 salto, 0x20 trim),
     `x = signed12((v1<<8|v2) & 0xFFF)`, y el siguiente byte pasa a ser `v2`.
     Si no: `x = signed7(v1)` (v1>63 → v1-128; rango -64..63).
   - Y: análogo con `v2` (y posible `v3`).
   - Aplicar delta (mm = /10). **Y se niega** en PEC: el formato guarda Y hacia
     abajo, al contrario que DST/EXP; así el dibujo no sale espejado.
4. Gráficos-icono: 1 icono en blanco (6×38 = 228 B a 0) + 1 por bloque de color
   (228 B cada uno). Para v1 podemos escribirlos en blanco.

Encoder PEC (port de pec_encode): máquina de estados con `jumping`/`init`:
- Puntada: si veníamos de salto, emitir antes `signed7(0), signed7(0)`; luego
  `write_stitch(dx, dy)` (short si cabe en -64..63, si no long 12-bit).
- Salto: si `init` → jump normal; si no → trimjump (ambos ejes long con flag
  0x10 y 0x20 respectivamente: `value & 0xFFF | 0x8000 | flag<<8`).
- Color: `FE B0` + alternar `02`/`01`.
- Fin: byte `0xFF`.

Helpers: `signed12(b) = ((b & 0xFFF) > 0x7FF) ? -0x1000 + (b & 0xFFF) : b & 0xFFF`.

---

## Plan de tests (cargo test)
1. `sample_design()` → escribir y leer todos los formatos escribibles → comparar:
   nº de puntadas no-salto, coordenadas (±0.25 mm) y nº de colores.
2. HUS: archivo mínimo construido a mano con flujos comprimidos válidos
   (`read_hus_minimo`). ✅
3. Fuzz ligero: truncar archivo a mitad y comprobar que no hay panic (solo Err).
4. Orientación: `orientacion_formatos_restantes` comprueba bytes de JEF, XXX,
   SEW, PCS, U01 y VP3 para un punto a +10 mm; `orientacion_caydo_ida_y_vuelta`
   cubre PES/DST/EXP; `shv_invierte_la_y_del_archivo` cubre SHV. Total de la
   suite: 108 tests que pasan + 1 ignorado (`preview_lettering`).

---

## VP3 (Pfaff) — lectura ✅ / escritura ✅ (F2b)

Magic: `%vsm%\0`. Cabecera con cadenas `u16be` + UTF-16BE ("Produced by
Software Ltd"), skip 7, cadena notas, skip 32, centro `int32be`/100 (mm,
Y con signo cambiado), skip 27, cadena, skip 24, cadena, `u16be` nº de bloques de
color.

Bloque de archivo: `00 02 00` + distancia int32be (parcheada) + cadena notas.
Bloque de diseño (`00 03 00` + distancia): centro ×100, límites, 4096s,
`xxPP\x01\x00`, cadena, `u16be` nº de bloques de color.

Bloque de color (`00 05 00` + distancia = hasta el final del bloque):
- posición inicial `int32be` ×100 (X) e `int32be` ×100 con signo invertido (Y),
  relativas al centro.
- hilo: nº colores `u8`, transición `u8`, por color: RGB `int24be` + partes
  `u8` + `u16be`; tipo `u8`, grosor `u8`, 3 cadenas (catálogo, descripción, marca).
- skip 15, `0A F6 00`, datos de puntadas hasta el final del bloque:
  - par con signo (0.1 mm): puntada.
  - `80 01` + `int16be` dx + `int16be` dy + `80 02`: movimiento largo.
  - `80 03`: recorte. `80 02` suelto: separador.
- byte `0x00` final.

VP3 no codifica saltos dentro de un bloque: el siguiente registro cruza la
distancia (así lo hace pyembroidery). Posiciones del archivo en 0.01 mm;
deltas en 0.1 mm. Escritura con parcheo de 3 distancias (020, 030, 050).
Centro y posición inicial del bloque llevan la Y invertida, pero los deltas de
puntada van con Y hacia abajo (la convención interna de pyembroidery). Por eso
el lector reconstruye toda la ruta en esa convención y después la niega
(`negate_y`), y el escritor voltea una copia antes de codificar.

## XXX (Singer) — lectura ✅ / escritura ✅ (F2b)

Cabecera: skip 0x17 bytes, `u32le` nº de registros (sin fin), skip 0x0C,
`u32le` nº de hilos, skip 2, ancho/alto `u16le`, última posición `u16le` (x, y),
extremos (-min_x, -min_y), skip 0x42 + 4 + 0x73 bytes, `u16le` 0x20, skip 8.

Puntadas desde 0x100 (Y hacia arriba, como el modelo):
- par con signo (0.1 mm): puntada.
- `7D`/`7E` + `i16le` x + `i16le` y: salto grande.
- `7F 01 dx dy`: salto; `7F 03`: recorte + movimiento; `7F 08`/`0A..17`:
  cambio de color; `7F 7F 02 14`: fin.
- `u32le` tras el bloque = offset del fin de puntadas.
- Colores al final: 2 bytes + `00 RR GG BB` por hilo + relleno hasta 21 +
  `FFFFFF00` + `00 01`.

## HUS (Husqvarna Viking) — solo lectura (F2b)

Cabecera: magic `u32le`, nº puntadas `u32le`, nº colores `u32le`, 4 extremos
`i16le`, offset comandos/X/Y `u32le` (bytes 20/24/28), etiqueta 8 bytes,
`u16le`, hilos (índices `u16le` a la carta HUS de 29 colores, byte 42).

Tres flujos comprimidos (comandos, X, Y) con Huffman/deslizamiento
(port de EmbCompress.expand): bloques de 16 bit, huffman de longitudes y
códigos de caracteres con saltos (0/1/2 → skip 1, 3+4bit, 20+9bit), tokens
≤255 literales, 510 fin, ≥256 coincidencia (longitud token-253, retroceso
posición+1). Comandos: 0x80 puntada, 0x81 salto, 0x84 cambio de color,
0x88 recorte, 0x90 fin. Los flujos X/Y guardan **Y hacia arriba**, como el
modelo; pyembroidery niega la Y porque su convención interna va hacia abajo.

Mapeo de color: los RGB del archivo (VP3/XXX/HUS) se convierten al índice
más cercano de DEFAULT_PALETTE (`nearest_palette_index`).


## SEW (Janome) — lectura OK / escritura OK (P3-1)

Cabecera: `u16le` nº de hilos + un `u16le` por hilo con el índice de la carta
SEW (79 colores); relleno hasta 0x1D78. Puntadas desde 0x1D78 (Y hacia arriba,
como el modelo):
- par de bytes con signo (0.1 mm): puntada.
- `80 04 dx dy`: salto; `80 01`: cambio de color (2 bytes extra);
  `80 10 dx dy`: puntada con control; otro control: fin.
Escritura: tramos de más de 127 (12,7 mm) se parten en saltos intermedios.

## PCS / PCQ / PCD (Pfaff) — lectura OK / escritura OK (P3-1)

Cabecera: versión `u8`, tipo de bastidor `u8`, `u16le` nº de hilos y, por hilo,
RGB `int24be` + 1 byte; `u16le` nº de puntadas. Registros de 9 bytes:
`00` + X `int24le` + `00` + Y `int24le` + control (`00` puntada, bit 0 cambio
de color, bit 2 salto). Unidades 1/6 mm (escala 6 sobre mm).

## U01 (Barudan) — lectura OK / escritura OK (P3-1)

Cabecera de 0x100 bytes: 0x80 de relleno, 4 extremos `i16le` (min_x, min_y,
max_x, max_y), `u32le` reservado, `u32le` nº de puntadas + 1 y última posición
`i16le`. Registros de 3 bytes (`control`, `|dy|`, `|dx|`) con bits de signo
0x40 (Y) y 0x20 (X); comando = control & 0x1F: 0 puntada, 1 salto, 9..17 cambio
de aguja (color), 0x18 fin. Fin de archivo `F8 00 00`. Tramos partidos a ±127.
El archivo guarda Y hacia abajo: el bit 0x40 marca Y positiva en el archivo, que
en nuestro modelo Y-arriba es negativa.

## SHV (Husqvarna Viking) — solo lectura (P3-1)

Cabecera: nombre en 0x56 (longitud `u8` + texto), ancho/alto, mapa de bits de
vista previa (4 + ceil(alto/2)×ancho), nº de hilos, 18 bytes, y por hilo
`u32be` puntadas + índice de color `u8` + 9 bytes. Puntadas relativas de dos
bytes con signo; `80 01` + 2×`i16be` salto largo, `80 02` fin de salto,
`80 03` separador. Los cambios de color se deducen del contador por hilo.
El archivo guarda **Y hacia abajo** (como la Y interna de pyembroidery); el
lector niega la Y para llevarla al modelo Y-arriba.

Mapeo de color: los RGB del archivo (VP3/XXX/HUS/PCS) y las cartas SEW/SHV se
convierten al índice más cercano de DEFAULT_PALETTE (`nearest_palette_index`).

## JPX (Janome) — solo lectura (P3-1)

Sustituye al supuesto «JMX»: no existe un formato de bordado `.jmx` documentado
(los registros de extensiones lo asignan a JMeter/JRiver). La referencia abierta
más cercana de Janome es **JPX**, que pyembroidery sí lee (`JpxReader.py`).

Cabecera: `u32le` desplazamiento al bloque de puntadas, relleno hasta 0x20,
`u32le` nº de hilos y tabla de índices `u32le` en 0x3C. Cuerpo a partir del
desplazamiento: pares de bytes `i8` con deltas de 1/10 mm; `80 02` salto,
`80 01` cambio de color (con desplazamiento opcional) y `80 10` fin. El archivo
guarda **Y hacia abajo**: el lector niega la Y. No hay escritor de referencia,
así que no se exporta.


## EMB — contenedor y vista previa

`.EMB` **no es un formato de puntadas**: es un contenedor de digitalización por
objetos (satén, relleno, lettering, appliqué…) del que el programa original
regenera las puntadas al abrirlo. Por eso no se puede cargar como diseño ni
convertir a DST sin reimplementar el modelo de objetos. Lo que sí incluye es una
imagen de simulación que EmbroideryCraft usa como referencia.

Contenedor: archivo compuesto **OLE2/CFB** (firma `D0 CF 11 E0 A1 B1 1A E1`) con
estos streams:

| Stream | Contenido |
|---|---|
| `Contents` | `[u32 tamaño][zlib]`; cabecera `0x193866DE`, bloques tipados y región de objetos (sin lista de puntadas) |
| `DesignDocument` | XOR con clave fija de 16 B desde +4 y después zlib; payload con cabecera `0x193866DE` (duplicado de `Contents` interno) |
| `DesignInformationDDD` | Conjunto de propiedades con blob de alta entropía (el nombre real del stream añade un prefijo del fabricante; no se usa para la vista previa) |
| `TRUEVIEW_ICON` | `[u32 tamaño][zlib]` → **JPEG** con la simulación del diseño |
| `DESIGN_ICON` | Icono pequeño (formato propio, no zlib) |
| `AUX_INFO` | 17 B (`01 00 00 00` + checksum) |
| `SummaryInformation` | Conjunto de propiedades estándar |

Gramática de los bloques tipados de `Contents` (verificada en 8 muestras):
registro = `u32 campo`, `u16 subcampo`, `u16 tipo`, y luego el valor:

- tipo 1: `u32 n` + `n` × `u32`
- tipo 3: `u32 n` + `n` × `f64`
- tipo 4: `u32 n` + `n` bytes (cadenas ANSI: `Barudan FDR-II Lockstitch`)
- tipo 5: `u32 n` + `n` UTF-16LE (nombre del diseño)
- tipo 6: `u32` inmediato (referencia a otro campo)
- tipo 9: `u32 n` + `n` × 8 B

La cabecera de 0x74 B da los rangos por aritmética (`H(0x24)=H(0x18)+H(0x1C)`,
etc.); tras los bloques tipados hay un catálogo opcional y la región de objetos,
que es la que aún no está documentada públicamente.

Lo que sí implementa EmbroideryCraft (`src/emb.rs`): leer el contenedor OLE2
(FAT, mini-FAT, DIFAT), sacar `TRUEVIEW_ICON`, descomprimir el zlib y devolver el
JPEG. Se usa en **Importar gráfico** y **Digitalización automática** como imagen
de referencia, y el lector de diseños avisa de que `.EMB` no guarda puntadas.

## Cartas de hilos
- PEC: 65 colores fijos (EmbThreadPec); JEF: carta propia (EmbThreadJef).
- v1: asignamos índices secuenciales sobre nuestra paleta; mapeo por RGB
  más cercano en F3.

