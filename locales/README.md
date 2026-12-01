# Idiomas de la interfaz

EmbroideryCraft traduce toda la interfaz —ventanas, avisos, instalador y
desinstalador— con ficheros de texto que cualquiera puede ampliar sin tocar
Rust. Cada idioma es **un solo fichero** dentro de esta carpeta y se elige en
**Ventana → Idioma**; el programa recuerda la elección.

- [`es.lang`](es.lang): español, el idioma fuente. Solo declara los metadatos.
- [`en.lang`](en.lang): inglés, la traducción completa de referencia.

## Formato

```text
# Comentario: empieza por #.
# La clave es el texto exacto en español; el valor es la traducción.

[meta]
name = English
code = en
authors = tu nombre

[Interfaz]
Abrir = Open
Guardar como… = Save as…
```

- La **clave** es el texto tal cual aparece en el código, en español. No se
  traduce ni se reescribe.
- El **valor** es la traducción. Puede quedar vacío para usar el español.
- Los metadatos `name`, `code` y `authors` son obligatorios. `name` es el nombre
  que aparece en el menú; `code` debe coincidir con el nombre del fichero.
- Las secciones entre corchetes (`[Interfaz]`, `[Instalador]`…) solo agrupan
  entradas para que el fichero sea legible; no cambian el resultado.
- Se admiten los escapes `\n`, `\t`, `\"`, `\\` y `\=`.
- Los marcadores `{}` se sustituyen en orden. Deben aparecer en la traducción
  tantas veces como en la clave original.
- Si falta una entrada, se usa el inglés y, si tampoco está, el español. Por eso
  una traducción parcial ya funciona y se puede completar poco a poco.

`build.rs` descubre todos los `locales/*.lang`, comprueba que no haya claves
repetidas ni metadatos incorrectos y genera los catálogos al compilar. También
detecta las llamadas `t("…")`, `tf("…")` y `tn("…")` de `src/` para avisar de
claves que falten.

## Añadir un idioma

1. Copia `locales/en.lang` a `locales/xx.lang` (por ejemplo, `fr.lang`).
2. Cambia `name`, `code` y `authors`, y traduce **solo los valores**. Conserva
   las claves en español y los `{}`.
3. Compila y abre el programa: el idioma aparece en **Ventana → Idioma**. Si el
   sistema está en ese idioma, se elige solo la primera vez.
4. Repasa la interfaz completa con el idioma nuevo: menús, avisos, diálogos,
   instalador y desinstalador. Los textos que se corten o suenen raros se
   corrigen en el mismo fichero.
5. Las capturas del manual son **propias de cada idioma**. En la revisión hay
   que aportar la carpeta `docs/manual/img/<código>/` con las 24 capturas y las
   14 tiras de herramientas en ese idioma, y actualizar el manual correspondiente
   (`docs/manual/manual.<código>.md`) para que las referencie.
6. Abre un pull request con el `.lang`, el manual y las capturas. No hace falta
   tocar código Rust.

## Capturas del manual

El manual español usa `docs/manual/img/` y el inglés
`docs/manual/img/en/` (incluida la subcarpeta `herramientas/`). Cada idioma
nuevo debe traer su propio juego: la interfaz cambia de ancho al traducirse y una
captura en otro idioma no sirve para explicar el menú.

Para regenerar las capturas de un idioma hacen falta el binario en modo
desarrollo y los conmutadores internos que usan los scripts del proyecto; el
proceso es el mismo que se siguió para el inglés y está descrito en
[`AGENTS.md`](../AGENTS.md).
