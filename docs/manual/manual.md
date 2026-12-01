# EmbroideryCraft — Manual de usuario

**Español** · [English](manual.en.md)

**Versión 1.1.0** · Licencia GPL-3.0-or-later
Proyecto: <https://github.com/edubox/EmbroideryCraft>

Este manual explica, con palabras sencillas y capturas, cómo instalar
EmbroideryCraft y cómo usar cada parte del programa: la pantalla de inicio, el
editor, las herramientas, las ventanas nuevas y todos los menús. No hace falta
saber programar ni conocer la jerga de las máquinas de bordar: cuando aparece un
término técnico se explica en el momento.

---

## Índice

1. [Qué es EmbroideryCraft](#qué-es-embroiderycraft)
2. [Descargar e instalar](#descargar-e-instalar)
   - [Windows](#windows)
   - [Linux](#linux)
3. [El primer arranque](#el-primer-arranque)
4. [El editor de un vistazo](#el-editor-de-un-vistazo)
5. [Las herramientas, una por una](#las-herramientas-una-por-una)
6. [Los tipos de puntada y sus ajustes](#los-tipos-de-puntada-y-sus-ajustes)
7. [Crear un diseño paso a paso](#crear-un-diseño-paso-a-paso)
8. [Propiedades del objeto](#propiedades-del-objeto)
9. [Escribir con Lettering](#escribir-con-lettering)
10. [Importar un gráfico vectorial](#importar-un-gráfico-vectorial)
11. [Digitalización automática y borrado de fondo](#digitalización-automática-y-borrado-de-fondo)
12. [Vista 3D de la prenda](#vista-3d-de-la-prenda)
13. [Dividir en varios bastidores](#dividir-en-varios-bastidores)
14. [Conversión por lotes](#conversión-por-lotes)
15. [Pestañas y grupos de trabajo](#pestañas-y-grupos-de-trabajo)
16. [Guardar, exportar y enviar](#guardar-exportar-y-enviar)
17. [Los menús, uno por uno](#los-menús-uno-por-uno)
18. [Atajos y gestos](#atajos-y-gestos)
19. [Problemas frecuentes](#problemas-frecuentes)
20. [Desinstalar](#desinstalar)
21. [Licencia y créditos](#licencia-y-créditos)

---

## Qué es EmbroideryCraft

EmbroideryCraft es un programa de escritorio para **crear, editar y ver diseños
de bordado**. Se trabaja sobre un lienzo medido en milímetros, se dibujan formas
y líneas, el programa las convierte en puntadas reales y el resultado se guarda
en los formatos que leen las máquinas domésticas e industriales.

Sirve para tres tareas distintas:

- **Digitalizar**: convertir un dibujo o una imagen en un bordado cosible.
- **Editar**: abrir un bordado que ya existe (DST, PES, JEF…) y cambiar colores,
  orden, tamaño o puntadas.
- **Comprobar**: ver cómo quedará sobre una camiseta o una toalla antes de coser,
  dividirlo por bastidores y preparar los archivos para la máquina.

Es software libre: se puede usar, copiar y modificar libremente bajo la licencia
GPL-3.0-or-later.

---

## Descargar e instalar

Las versiones publicadas están en la página de *releases* del proyecto:

<https://github.com/edubox/EmbroideryCraft/releases>

Hay dos paquetes, uno para Windows y otro para Linux. Los dos incluyen el
programa, la documentación y un instalador que **no necesita permisos de
administrador**.

### Windows

1. Descarga `EmbroideryCraft-1.1.0-win64.zip`.
2. Haz clic derecho sobre el ZIP y elige **Extraer todo…**. Extrae la carpeta
   completa, por ejemplo en el Escritorio o en Descargas.
3. Abre la carpeta extraída y ejecuta **`Instalar EmbroideryCraft.exe`**.
4. El instalador muestra la versión que va a instalar y la carpeta de destino.
   Puedes cambiarla con **Cambiar…** y decidir si quieres un acceso directo en el
   escritorio.

![Instalador de EmbroideryCraft](img/22-instalador.png)

1. Carpeta de instalación. Por defecto es una carpeta del usuario
   (`...\AppData\Local\Programs\EmbroideryCraft`), así que no hace falta ser
   administrador. **Cambiar…** permite elegir otra.
2. **Crear un acceso directo en el escritorio**: márcalo si quieres el icono en
   el escritorio.
3. **Instalar**: copia los archivos y crea el acceso del menú Inicio.
4. **Cancelar**: cierra sin tocar nada.

5. Al terminar aparece la pantalla de confirmación:

![Instalación terminada](img/23-instalador-listo.png)

1. **Cerrar**: cierra el instalador.
2. **Abrir EmbroideryCraft**: arranca el programa en ese momento.

El instalador compara la versión del paquete con la que ya tengas instalada. Si
existe una anterior, la actualiza en el mismo sitio conservando tus ajustes; si
es la misma, permite repararla.

> El instalador y el desinstalador van **dentro del ZIP**, junto al programa.
> No hay que descargar nada más.

Para abrir el programa más tarde: menú **Inicio → EmbroideryCraft**, el acceso
directo del escritorio o el archivo `embroiderycraft.exe` de la carpeta de
instalación.

### Linux

1. Descarga `EmbroideryCraft-1.1.0-linux-x86_64.tar.gz`.
2. Extrae el paquete:
   `tar -xzf EmbroideryCraft-1.1.0-linux-x86_64.tar.gz`
3. Entra en la carpeta y ejecuta el instalador:
   `./instalar.sh`
   Instala en `~/.local` (tu carpeta personal) y crea el lanzador del menú de
   aplicaciones. No pide contraseña de administrador.
4. Abre **EmbroideryCraft** desde el menú de aplicaciones.

Si prefieres no instalar nada, el binario `embroiderycraft` funciona directamente
desde la carpeta extraída.

---

## El primer arranque

Al abrir el programa aparece la pantalla de **Comienzo**:

![Pantalla de Comienzo](img/01-comienzo.png)

1. **Nuevo diseño**: abre el editor con un lienzo vacío para empezar de cero.
2. **Abiertos recientemente**: los últimos diseños que hayas abierto. Si es la
   primera vez estará vacío; el enlace **Abrir otro diseño…** abre el explorador
   de archivos.
3. **Ver el proyecto en GitHub**: abre la página del proyecto en el navegador.
4. **Versión**: número de versión que estás usando (1.1.0 en este manual).

Desde esta pantalla también se puede arrastrar un archivo de bordado sobre la
ventana para abrirlo, o usar **Archivo → Abrir…** una vez dentro del editor.

### Idioma de la interfaz

La interfaz, los avisos, el instalador y el desinstalador están traducidos al
español y al inglés. El idioma se cambia en **Ventana → Idioma**; el programa lo
recuerda en `%APPDATA%\EmbroideryCraft\idioma.txt` (en Linux,
`~/.local/share/EmbroideryCraft/idioma.txt`) y la primera vez sigue el idioma
del sistema.

> **Añadir un idioma.** Cada idioma es un único archivo dentro de `locales/`
> (`es.lang`, `en.lang`…). Copia `locales/en.lang`, traduce los valores y abre
> una solicitud de cambio con el `.lang`, el manual traducido y sus propias
> capturas; consulta [`locales/README.md`](../../locales/README.md). No hay que
> tocar código Rust.

---

## El editor de un vistazo

La ventana del editor se divide en zonas fijas. La siguiente captura las numera:

![El editor de EmbroideryCraft](img/02-editor.png)

1. **Barra de menús**: Archivo, Editar, Ver, Diseño, Objeto, Organizar, Función,
   Puntada, Gráficos, Configuración, Ventana y Ayuda. Se explican uno por uno más
   adelante.
2. **Barra de herramientas**: botones de uso frecuente (nuevo, abrir, guardar,
   imprimir, deshacer, rehacer, cortar, copiar, pegar…), los conmutadores de
   vista y los controles de zoom.
3. **Lectura de posición, tamaño y escala**: muestra en milímetros la posición y
   el tamaño de la selección, y la escala aplicada.
4. **Color nuevo y contornos**: el color con el que se crearán los objetos
   nuevos y los motivos de contorno disponibles.
5. **Motivos de relleno**: los doce patrones de relleno que se pueden aplicar con
   un clic.
6. **Columna de herramientas**: elige qué se dibuja o qué se edita. Cada botón
   puede contener varias herramientas: un **clic derecho** abre la barra del
   grupo con todas las variantes.
7. **Lienzo y bastidor**: el área de trabajo. El cuadrado azul es el límite del
   bastidor; la cuadrícula y las reglas ayudan a medir.
8. **Propiedades del objeto**: los ajustes del objeto seleccionado (color,
   puntada, densidad, efecto, posición…).
9. **Barra de estado**: consejos de la herramienta activa, medidas del diseño y
   posición del puntero en milímetros.
10. **Colorway**: combinaciones de hilos del diseño. Permite probar colores sin
    cambiar la geometría.

### La barra de menús

Los menús agrupan todo lo que no cabe en botones. El capítulo
[Los menús, uno por uno](#los-menús-uno-por-uno) los recorre completos, con una
captura de cada uno.

### La barra de herramientas

De izquierda a derecha:

- **Archivo**: nuevo, abrir, guardar e imprimir.
- **Edición**: deshacer, rehacer, cortar, copiar, pegar y duplicar.
- **Vista**: mostrar/ocultar puntadas, cuadrícula y paletas; ajustar el bastidor
  a la ventana; acercar y alejar.
- **Paletas de herramientas**: activan o desactivan la paleta tradicional y la
  de gráficos en la columna izquierda.
- **Controles de dibujo**: cuando hay una herramienta activa aparecen aquí sus
  opciones (ángulo, densidad, espejo, etc.).
- **Utilidades**: cuenta gotas, opciones, “Mis bastidores”, reproductor de
  puntadas y el botón de información.

Los botones con un pequeño triángulo tienen más opciones: mantén el puntero
encima para leer su nombre.

### La fila de colores y puntadas

Debajo de la barra de herramientas hay tres franjas:

1. **Color nuevo**: el color que se aplicará al siguiente objeto. La primera
   muestra es “sin color” (contorno); las demás son hilos de la paleta.
2. **Contornos**: doce motivos decorativos para bordar el borde de una forma.
3. **Rellenos**: doce motivos de relleno (líneas paralelas, cuadros, ondas,
   puntos, etc.).

Al pulsar un motivo con un objeto seleccionado, el cambio se aplica a ese
objeto; sin selección, se convierte en el valor de los objetos nuevos.

### La columna de herramientas

Se organiza por grupos, separados por líneas. Muchos grupos muestran una sola
herramienta pero esconden más: el **triángulo** de la esquina inferior derecha
avisa de que hay variantes, y **clic derecho sobre el botón** (o mantenerlo
pulsado) abre una barra lateral con todas. El capítulo
[Las herramientas, una por una](#las-herramientas-una-por-una) las detalla todas
con el botón ampliado y la barra numerada.

### El lienzo y el bastidor

- La **cuadrícula** y las **reglas** se activan en **Ver**.
- El **cuadrado azul** marca el bastidor configurado para el diseño. Se puede
  ocultar con **Ver → Mostrar límite del bastidor (guía azul)**.
- La **retícula roja** del centro es el origen de coordenadas (0, 0).
- **Rueda del ratón**: acerca y aleja.
- **Botón central del ratón** (o la herramienta Pan): desplaza el lienzo.
- Al dibujar, **Shift** ajusta a pasos de 1 mm y **Ctrl** a pasos de 10 mm.

### El panel de propiedades

A la derecha aparece **Propiedades de objeto** con los datos del objeto
seleccionado. Si no hay selección, explica cómo seleccionar. El contenido cambia
según el tipo de objeto: no es lo mismo un relleno que una línea satén o un
texto. Se explica en [Propiedades del objeto](#propiedades-del-objeto).

### La barra de estado y los colorways

La barra inferior tiene tres partes:

- **Izquierda/centro**: el nombre del diseño, el número de puntadas, saltos y
  cambios de color, el tamaño en milímetros y el consejo de la herramienta.
- **Derecha**: el modo de visualización (por ejemplo “Plumetis Auto 90 %”), el
  nombre del programa y la posición del puntero.
- **Abajo del todo**: el selector de **Colorway** y los hilos de cada color.

---

## Las herramientas, una por una

La columna izquierda reúne las herramientas en grupos. El botón grande es la
herramienta **principal** del grupo; si lleva un pequeño triángulo en la esquina
inferior derecha, esconde más variantes. **Clic derecho** (o mantener pulsado)
abre la barra con todas.

En las figuras de este capítulo, el botón aparece **ampliado y con recuadro
rojo**; a su derecha está la barra que se abre, con cada herramienta numerada.
Los números remiten a la tabla que acompaña a la figura.

### Selección

![Botón y variantes de Selección](img/herramientas/01-seleccion.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Selección | Clic sobre un objeto; arrastra en vacío para el marco; arrastra un objeto para moverlo; **Supr** lo borra. |
| 2 | Selección libre | Arrastra un trazo cerrado alrededor de los objetos que quieras seleccionar. |
| 3 | Seleccionar actual | Un clic selecciona el objeto que toques, sin marco. |
| 4 | Selección polígono | Marca vértices alrededor de los objetos; cierra con **Enter** o en el primer vértice. |
| 5 | Selección polilínea | Traza una línea que toque los objetos; **Enter** selecciona todo lo que haya tocado. |

Con varios objetos seleccionados, la barra de opciones ofrece alinear, espejar,
girar y agrupar.

### Reforma y visualización

![Botón y variantes de Reforma](img/herramientas/02-reforma.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Reforma | Selecciona un objeto y arrastra sus puntos de control. Doble clic en un tramo inserta un punto; clic derecho sobre un punto lo elimina. |
| 2 | Nodos | Muestra los puntos de control de la selección. |
| 3 | Bézier | Muestra los tiradores de las curvas. |
| 4 | Ángulos | Muestra el ángulo de puntada de cada relleno. |
| 5 | Entrada | Muestra los puntos de entrada y salida. |
| 6 | Puntada | Edición puntada a puntada: clic para elegir, arrastra para mover, **Supr** borra y **Ctrl+Z** deshace. |
| 7 | Última | Conserva la última puntada del objeto. |
| 8 | Omitir | Omite la última puntada, útil para que no se note el remate. |

### Zoom y desplazamiento

![Botón y variantes de Zoom](img/herramientas/03-zoom-pan.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Zoom | Clic acerca, clic derecho aleja y arrastrar un rectángulo amplía esa zona. |
| 2 | Pan | Arrastra el lienzo. El botón central del ratón desplaza con cualquier herramienta. |

### Corrida, triple y bean

![Botón y variantes de Corrida](img/herramientas/04-corridas.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Corrida | Clic para colocar puntos; **Enter**, doble clic o clic derecho termina; **Retroceso** borra el último punto y **Esc** cancela. |
| 2 | Triple | Igual, pero cada tramo se cose tres veces (más resistente). |
| 3 | Bean | Cada tramo se cose ida-vuelta-ida; refuerzos y contornos gruesos. |

### Satén y flecos

![Botón y variantes de Satén](img/herramientas/05-saten-flecos.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Satén | Marca el eje de la columna con clics y pulsa **Enter**. El ancho se ajusta en Propiedades. |
| 2 | Flecos | Marca la línea de anclaje; el satén sale hacia el lado elegido (8 mm por defecto). Para toallas y bordes de borlas. |

### Entradas A, B y C

![Botón y variantes de Entrada A](img/herramientas/06-entradas.png)

Son tres formas de construir una columna satén entre dos bordes:

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Entrada A | Alterna puntos de ambos bordes (A-B-A-B…). |
| 2 | Entrada B | Para bordes curvos, con suavizado automático. |
| 3 | Entrada C | Bordes curvos con una subcapa central de puntada corrida. |

### Relleno

![Botón de Relleno](img/herramientas/07-relleno.png)

**Relleno** no tiene variantes: es el único botón del grupo. Traza el contorno
cerrado con clics y pulsa **Enter** o haz clic derecho para rellenar. El ángulo
y la densidad se cambian en Propiedades o en el menú **Puntada**.

### Ángulo y agujeros

![Botón y variantes de Ángulo](img/herramientas/08-angulo-agujeros.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Ángulo | Arrastra una línea sobre un relleno seleccionado para fijar su ángulo de puntada. |
| 2 | Agujero | Con un relleno seleccionado, dibuja el contorno del hueco y pulsa **Enter** o doble clic. |
| 3 | Quitar | Clic dentro de un agujero para volver a abrirlo. |
| 4 | Rellenar | Clic sobre un relleno para quitar todos sus agujeros. |

### Formas básicas

![Botón y variantes de Formas](img/herramientas/09-formas.png)

Todas se dibujan igual: arrastra para marcar el rectángulo que las contiene (o
haz dos clics) y quedan como relleno, listas para cambiar color y puntada. El
arco se traza con tres clics.

| # | Forma | # | Forma |
|---|---|---|---|
| 1 | Polígono | 7 | Hexágono |
| 2 | Círculo | 8 | Triángulo |
| 3 | Elipse | 9 | Estrella |
| 4 | Rectángulo | 10 | Corazón |
| 5 | Rectángulo redondeado | 11 | Cruz |
| 6 | Diamante | 12 | Arco |

### Mano alzada

![Botón y variantes de Mano alzada](img/herramientas/10-mano-alzada.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Mano alzada abierta | Arrastra para dibujar una corrida libre. |
| 2 | Mano alzada cerrada | Arrastra para dibujar un relleno libre. |

### Lettering y cuentagotas

![Botón y variantes de Lettering](img/herramientas/11-lettering.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Lettering | Haz clic en el lienzo y escribe el texto. Se explica en [Escribir con Lettering](#escribir-con-lettering). |
| 2 | Cuentagotas | Toma el color de un objeto para usarlo como color nuevo. |

### Equipos, monograma, ojal y base

![Botón y variantes de Equipos](img/herramientas/12-equipos.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Equipos | Clic en el lienzo y escribe los nombres, uno por línea; crea un objeto de texto por nombre. |
| 2 | Monograma | Plantilla de iniciales con marco y adornos. |
| 3 | Ojal | Genera un ojal bordado (perforación con remate satén). |
| 4 | Base | Capa de puntada de base (laydown) para fijar el tejido antes del relleno. |

### Desfases, bordes y mezcla

![Botón y variantes de Desfase](img/herramientas/13-desfases.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Desfase | Crea un contorno paralelo a la forma, a la distancia indicada. |
| 2 | Contorno | Varios anillos de desfase alrededor de un relleno. |
| 3 | Abierto | Desfase de una línea abierta. |
| 4 | Borde | Añade un borde decorativo. |
| 5 | Mezcla | Interpola varias formas entre dos contornos (multi blend). |

### Automatización

![Botón y variantes de Automatización](img/herramientas/14-automatizacion.png)

| # | Herramienta | Cómo se usa |
|---|---|---|
| 1 | Auto | Abre la digitalización automática de una imagen. |
| 2 | Envolvente | Deforma un texto o grupo siguiendo una curva. |
| 3 | Forma | Conformado: empujar, tirar y suavizar los puntos de la selección. |
| 4 | Espejo | Fusión por espejo de la selección. |

---

## Los tipos de puntada y sus ajustes

Cada objeto tiene un **tipo de puntada** que se elige al crearlo y se puede
cambiar después en Propiedades. Los ajustes habituales son:

- **Densidad / espaciado**: separación entre pasadas. Menos separación = más
  hilo y más cuerpo; más separación = bordado más ligero.
- **Ángulo**: dirección de las pasadas del relleno.
- **Compensación**: corrige el “pellizco” del hilo al girar en las esquinas.
- **Underlay**: puntada de base bajo el relleno, para que el tejido no se hunda.
- **Entrada/salida**: dónde empieza y termina el objeto.
- **Repeticiones**: cuántas veces se cose el mismo objeto.

### Corrida, triple y bean

Son líneas. La corrida es la básica; la triple refuerza; la bean hace tres
pasadas por tramo y se usa en letras pequeñas y contornos.

### Satén

Columna de pasadas juntas que cubre una franja. Se ajusta el **ancho** y la
**densidad**. Es la puntada de los bordes de las letras y de los contornos
brillantes.

### Relleno y efectos

El relleno normal hace pasadas paralelas dentro de una forma. Además del relleno
clásico hay efectos que lo sustituyen sin cambiar la geometría:

- **E-stitch**, **Florentine**, **Irregular**, **Liquid** y **Flex division**
  están en **Puntada → Efectos**.
- **Aplique**, **Punto de cruz** y **Encaje FSL** se eligen en
  **Propiedades → Efecto → Tipo**.

El campo **Intensidad** cambia el tamaño del efecto. Para quitar un efecto:
**Puntada → Efectos → Quitar efecto**.

### Aplique

Rellena la forma dejando un margen para colocar y coser una pieza de tela. Es el
punto de los nombres y escudos con tela superpuesta. La intensidad es el margen
(en milímetros). Flujo típico:

1. Dibuja o importa la forma.
2. En Propiedades elige **Efecto → Aplique**.
3. Ajusta la intensidad (margen) según el grosor de la tela.
4. Cose primero la guía, coloca la tela y termina el borde satén.

### Punto de cruz

Rellena con aspas (X) en rejilla, como el bordado de punto de cruz. La
intensidad controla el tamaño del aspa. Queda mejor en formas grandes y con poca
densidad de detalle.

### Encaje FSL

Encaje de hilo libre: borde satén denso y una celosía interior de barras que se
sostiene sola. Se cose sobre **hilo soluble en agua** y después se recorta. La
intensidad ajusta el grosor de la celosía.

### Flecos

El objeto Flecos crea una tira de satén con flecos hacia un lado. En Propiedades
se ajustan el largo, la separación y el estilo. Estos objetos se cosen primero;
la hoja de producción (**Archivo → Guardar hoja de producción…**) recuerda los
pasos.

### Lentejuelas

Rellena una forma con discos de lentejuela simulados (anillo satén y fijación
central). Se activa desde **Gráficos → Lentejuelas** y se ajusta el diámetro, la
separación y el volteo en Propiedades.

---

## Crear un diseño paso a paso

1. **Archivo → Nuevo diseño** (o el botón **Nuevo diseño** de Comienzo).
2. Elige el bastidor en **Diseño → Auto bastidor…** o en **Mis bastidores**.
   El cuadrado azul del lienzo muestra el área disponible.
3. Selecciona una herramienta de forma (por ejemplo **Círculo**) y arrastra
   sobre el lienzo.
4. Cambia el color en la fila **Color nuevo** y elige un **Relleno**.
5. Ajusta ángulo y densidad en el panel de Propiedades.
6. Añade más objetos: letras, formas, líneas.
7. Ordena la costura en **Objeto → Secuenciar → Orden de puntada…**.
8. Comprueba el resultado en **Ver → Vista 3D (prenda)…**.
9. Guarda el proyecto con **Archivo → Guardar** y exporta el archivo de máquina
   con **Archivo → Exportar archivo de máquina…**.

Consejo: trabaja con **Shift** para mover en pasos de 1 mm y **Ctrl** para pasos
de 10 mm. **Ctrl+Z** deshace hasta 100 pasos.

---

## Propiedades del objeto

El panel derecho muestra, según el objeto:

- **Posición y tamaño**: X, Y, ancho, alto y escala. Se pueden escribir valores
  exactos.
- **Color**: hilo del objeto y color del contorno.
- **Tipo de puntada**: corrida, satén, relleno, flecos, lentejuelas, texto…
- **Densidad / espaciado**, **ángulo**, **compensación** y **underlay**.
- **Efecto**: tipo e intensidad (aquí están Aplique, Punto de cruz y FSL).
- **Motivo de relleno y de contorno**.
- **Repeticiones** y **omitir última puntada**.
- **Bloqueo**: impide mover o editar el objeto sin desbloquearlo.

Los cambios se aplican al instante y se pueden deshacer. Con varios objetos
seleccionados, el panel permite aplicar un valor común.

---

## Escribir con Lettering

1. Elige la herramienta **Lettering**.
2. Haz clic en el lienzo donde quieras el texto.
3. Escribe en el cuadro de texto. **Enter** crea una línea nueva; el botón de
   confirmar aplica el texto.
4. En Propiedades elige la fuente, la altura, el espaciado entre letras y el
   tipo de puntada (normalmente satén).
5. Para ajustes finos abre **Diseño → Crear letra…** o
   **Configuración → Administrar letras refinadas…**, donde se pueden añadir
   pares de *kerning* manuales.

EmbroideryCraft incluye tres fuentes libres (Noto Sans, Noto Sans Bold y Noto
Serif) y usa también las tipografías instaladas en el sistema. El buscador del
selector de fuentes filtra por nombre.

Si el texto lleva acentos o eñes, no hay problema: se convierten en curvas al
compilar.

---

## Importar un gráfico vectorial

Los dibujos vectoriales (los que están hechos con curvas, no con píxeles) se
importan como **objetos editables**: cada forma se convierte en un relleno o una
corrida, con el hilo más parecido de la paleta.

1. Abre **Gráficos → Importar vectorial (SVG, EPS, AI)…**.
2. Elige el archivo. Se admiten:
   - **SVG** (Inkscape, Illustrator, Figma, CorelDRAW…).
   - **EPS/PS** clásico.
   - **AI clásico** (el que guarda Illustrator como PostScript).
3. Acepta. Las formas aparecen centradas en el lienzo, seleccionadas.

![Diseño importado desde un SVG](img/15-importar-vectorial.png)

1. Objetos creados a partir del vector, ya seleccionados.
2. Contador de objetos del diseño.
3. Propiedades de la selección.
4. Opciones de la selección (espejo, giro).

El diálogo de apertura es el habitual del sistema:

![Diálogo para elegir el archivo vectorial](img/16-dialogo-vectorial.png)

1. **Nombre**: archivo elegido.
2. **Tipo**: filtro de formatos vectoriales.
3. **Abrir**.

> **Archivos AI modernos**: si el `.ai` se guardó con la opción de compatibilidad
> PDF, el programa no puede leerlo y avisa. Ábrelo en Illustrator y guárdalo
> como **SVG** o como **EPS**.

Los agujeros se detectan por anidamiento: una forma dentro de otra se convierte
en hueco del relleno. Los colores se asignan al hilo más cercano de la paleta;
luego se pueden cambiar uno a uno.

---

## Digitalización automática y borrado de fondo

Convierte una imagen (PNG, JPG o WebP) en rellenos. Es la vía rápida para un
logotipo o un dibujo con pocos colores.

También acepta un **`.EMB`**: de ese archivo se toma su vista previa (la
simulación del diseño) y se digitaliza igual que una imagen. Es la forma de
recuperar un diseño cuando no tienes el `.DST` a mano, aunque el resultado
depende de la resolución de la vista previa.

1. **Gráficos → Digitalización automática (PNG, JPG, WebP)…**.
2. Pulsa **Elegir imagen…** y abre el archivo.
3. La vista previa muestra la imagen. Los cuadros de color son el fondo que se
   va a descartar.
4. Ajusta la tolerancia y, si hace falta, **pulsa sobre una zona de la vista
   previa**: se borra **toda la zona conectada de ese mismo color** (con la
   tolerancia marcada). Es la forma rápida de quitar un fondo irregular.
5. Pulsa **Trazar como rellenos**.

![Digitalización automática](img/21-digitizacion-auto.png)

1. **Elegir imagen…** / **Quitar**: carga o descarta la imagen.
2. **Quitar fondo (desde los bordes)**: elimina el fondo que toca el borde.
3. **Tolerancia de fondo**: cuánto se parece un color al fondo para borrarlo.
4. **Recortes a mano**: **Deshacer último** y **Restablecer recortes**.
5. **Ancho del diseño**: tamaño final en milímetros.
6. **Umbral de blanco**: qué se considera blanco (útil en escaneos).
7. **Conservar agujeros interiores**: mantiene los huecos del dibujo.
8. **Trazar como rellenos** / **Cerrar**.

Consejos:

- Empieza con tolerancia baja (10–24) y súbela solo si quedan restos de fondo.
- El **área mínima** descarta manchas pequeñas; la **simplificación** suaviza
  los bordes dentados.
- Cada clic de borrado se puede deshacer; **Restablecer recortes** vuelve al
  estado inicial.

---

## Vista 3D de la prenda

Sirve para ver el bordado sobre una tela antes de coserlo.

1. Abre **Ver → Vista 3D (prenda)…**.
2. Elige la prenda y gira la vista con el ratón.

![Vista 3D](img/17-vista3d.png)

1. **Prenda**: Tela plana, Camiseta o Toalla.
2. **Mostrar prenda** y **Girar solo**: oculta la prenda para ver solo el
   bordado o hace que gire despacio.
3. **Volumen del hilo**: grosor aparente del hilo.
4. **Zoom** y **Centrar vista**.
5. **Zona 3D**: arrastra para girar y usa la rueda para acercar.
6. Recuento de puntadas que se está mostrando.

La vista 3D es una simulación de aspecto, no cambia el diseño. Al cerrar la
ventana se vuelve al lienzo 2D sin modificar nada.

---

## Dividir en varios bastidores

Cuando un diseño no cabe en el bastidor de la máquina, se reparte en piezas que
sí caben, con un margen de solape para alinear la costura.

1. Selecciona los objetos que quieres dividir (o todo con **Ctrl+A**).
2. Abre **Archivo → Dividir en varios bastidores…**.
3. Indica el bastidor, el solape y el patrón de nombres.
4. Pulsa **Calcular piezas**.
5. Revisa la vista previa y pulsa **Crear pestañas** para abrir cada pieza como
   una pestaña agrupada, o **Exportar piezas…** para guardar los archivos.

![Dividir en varios bastidores](img/18-dividir-bastidores.png)

1. **Bastidor**: ancho × alto de la máquina. **Usar el lienzo** toma el bastidor
   del diseño actual.
2. **Solape entre piezas**: cuánto se solapan las piezas para coserlas alineadas.
3. **Nombres**: patrón con las etiquetas `{nombre}`, `{Fila}`, `{Col}`, `{n}` y
   `{fecha}`.
4. **Calcular piezas**, **Crear pestañas**, **Exportar piezas…**.
5. Resumen: número de piezas, columnas y filas.
6. Vista previa con cada pieza numerada (1-1, 1-2…).

Si el diseño no tiene objetos editables (por ejemplo, un bordado importado sin
contornos), el programa avisa de que no hay nada que dividir; en ese caso hay
que usar **Función → Reconocer objetos/contornos** o dibujar las formas.

---

## Conversión por lotes

Convierte muchos archivos a la vez, con nombres automáticos y división opcional
por bastidor.

1. Abre **Archivo → Conversión por lotes…**.
2. Añade archivos o una carpeta entera.
3. Elige la carpeta de salida, el formato y el patrón de nombres.
4. Pulsa **Convertir**. La barra de estado indica el progreso y el resultado.

![Conversión por lotes](img/20-conversion-lotes.png)

1. **Añadir archivos…**: selecciona uno o varios archivos.
2. **Añadir carpeta…**: añade todos los bordados de una carpeta.
3. **Carpeta de salida**: dónde se guardan los resultados.
4. **Formato** y **Nombres**: formato de destino y plantilla del nombre. Las
   etiquetas disponibles son `{nombre}`, `{n}`, `{nn}`, `{Fila}`, `{Col}`,
   `{formato}` y `{fecha}`.
5. **Convertir**.

Si marcas **Dividir por bastidor**, cada archivo se parte como en el capítulo
anterior y se generan todas las piezas.

---

## Pestañas y grupos de trabajo

El editor puede tener varios documentos abiertos a la vez, cada uno en una
pestaña. Las pestañas se pueden organizar en **grupos** y la ventana se puede
dividir para ver dos documentos a la vez.

![Pestañas de varios documentos](img/19-pestanas-grupos.png)

- Cada pestaña muestra el nombre del documento.
- **Clic derecho sobre una pestaña → Grupo de pestañas** asigna esa pestaña a
  uno de los cinco grupos (un punto de color la identifica).
- **Ventana → Nuevo grupo de pestañas…** mete la pestaña activa en el primer
  grupo libre.
- **Ventana → Mover a grupo de pestañas → Grupo 1–5** mueve la pestaña activa;
  **Quitar del grupo** la saca de todos.
- **Ventana → Dividir ventana** (o **Ver → Dividir la ventana en dos vistas**)
  muestra dos vistas lado a lado.
- **Ventana → Eliminar mosaico** vuelve a la vista única.

![Ventana → Mover a grupo de pestañas y su submenú](img/24-menu-ventana-grupos.png)

En la figura, **Dividir ventana** está disponible y **Eliminar mosaico** aparece
en gris: cada entrada se habilita solo cuando la ventana está en el estado
contrario. En el submenú, **Quitar del grupo** se activa únicamente si la
pestaña ya pertenece a uno.

Al crear piezas con **Dividir en varios bastidores**, las piezas se abren como
pestañas dentro de un grupo, para coserlas en orden.

---

## Guardar, exportar y enviar

### Guardar el proyecto

**Archivo → Guardar** y **Guardar como…** guardan el proyecto con los objetos
editables, los colorways y los ajustes. Es el archivo con el que se sigue
trabajando.

### Exportar el bordado

**Archivo → Exportar archivo de máquina…** guarda el diseño en el formato de la
máquina. Formatos disponibles:

| Formato | Leer | Escribir |
|---|---|---|
| DST (Tajima) | Sí | Sí |
| EXP (Melco) | Sí | Sí |
| PES / PEC (Brother) | Sí | Sí |
| JEF (Janome) | Sí | Sí |
| VP3 (Pfaff) | Sí | Sí |
| XXX (Singer) | Sí | Sí |
| HUS (Husqvarna) | Sí | No |
| SEW (Janome) | Sí | Sí |
| PCS / PCQ / PCD (Pfaff) | Sí | Sí |
| U01 (Barudan) | Sí | Sí |
| JPX (Janome) | Sí | No |
| SHV (Husqvarna Viking) | Sí | No |

**EMB** no aparece como diseño abrible porque no guarda puntadas: es un
contenedor de digitalización por objetos (satén, relleno, lettering) y no
incluye la lista de puntadas. Lo que sí se puede hacer es usar su **vista
previa** como imagen de referencia: en **Importar gráfico** o en
**Digitalización automática**, elige el `.EMB` y EmbroideryCraft extrae la
simulación del diseño (por ejemplo, 256 × 256 px) para trazarla encima o
digitalizarla de nuevo. Si necesitas las puntadas originales, expórtalas como
**DST** desde el programa que creó el archivo y ábrelas aquí; DST es el formato
de trabajo por defecto.

### Otras salidas

- **Generar salidas…**: crea PNG, SVG y DST en una carpeta, con el nombre del
  diseño.
- **Exportar para Caydo (PES + DST + EXP)…**: copia los tres formatos a una
  carpeta con nombres cortos en mayúsculas, para que la máquina elija el mejor.
  La CE01 no tiene conexión por cable: copia esa carpeta al pendrive y conéctalo
  a la máquina.
- **Exportar diseño como vector…**: guarda un SVG.
- **Capturar diseño como bitmap…**: guarda un PNG con la vista actual.
- **Guardar hoja de producción…**: texto con las instrucciones de costura
  (especialmente para flecos).

### Enviar a la máquina

- **Archivo → Enviar a máquina (Stitch Manager)…**: conexión por puerto serie,
  TCP/LAN, carpeta vigilada o simulador. Se configura en
  **Configuración → Hardware Setup (conexiones de máquina)…**.
- **Archivo → Enviar a cola…**: añade el trabajo a una cola que envía los
  pendientes en orden a una o varias máquinas.

---

## Los menús, uno por uno

> EmbroideryCraft muestra los menús completos de un editor profesional. Todos
> los elementos descritos aquí ejecutan una acción real; los formatos y las
> funciones que aún no se importan se indican en sus propias secciones.

### Archivo

![Menú Archivo](img/03-menu-archivo.png)

| Elemento | Para qué sirve |
|---|---|
| Nuevo diseño | Abre un lienzo vacío. |
| Nuevo de plantilla | Catálogo de dibujos de plantilla para empezar. |
| Abrir… | Abre un bordado (DST, EXP, PES, PEC, JEF, VP3, XXX, HUS, SEW, PCS, U01, SHV, JPX). |
| Abrir reciente | Últimos diseños; incluye “Cargar diseño de ejemplo”. |
| Cerrar / Cerrar todo | Cierra el documento activo o todos. |
| Guardar / Guardar como… | Guarda el proyecto editable. |
| Guardar como plantilla… | Guarda el diseño como plantilla (monograma, equipo…). |
| Imprimir… / Vista previa de impresión… | Abre la vista de impresión. |
| Importar bordado… | Igual que Abrir, pensado para incorporar un bordado a otro. |
| Importar gráfico… | Añade una imagen de referencia (PNG, JPG, WebP) o la vista previa de un `.EMB`. |
| Exportar archivo de máquina… | Guarda en el formato de la máquina. |
| Generar salidas… | PNG + SVG + DST en una carpeta. |
| Exportar para Caydo (PES + DST + EXP)… | Tres formatos para la carpeta del pendrive. |
| Dividir en varios bastidores… | Reparte el diseño en piezas. |
| Conversión por lotes… | Convierte muchos archivos a la vez. |
| Enviar a máquina (Stitch Manager)… | Envía por serie, red o carpeta. |
| Enviar a cola… | Añade el trabajo a la cola de envío. |
| Exportar diseño como vector… | Guarda un SVG. |
| Capturar diseño como bitmap… | Guarda un PNG. |
| Guardar hoja de producción… | Instrucciones de costura en texto. |
| Propiedades del diseño… | Resume tamaño, puntadas, saltos y colores. |
| Salir | Cierra el programa. |

### Editar

![Menú Editar](img/04-menu-editar.png)

| Elemento | Para qué sirve |
|---|---|
| Deshacer / Rehacer | Revierte o repite el último cambio (100 pasos). |
| Cortar / Copiar / Pegar | Portapapeles normal. |
| Pegar después del seleccionado | Pega el objeto justo detrás del actual. |
| Pegar especial | Variantes de pegado (en su sitio, centrado…). |
| Duplicar / Duplicar con desplazamiento | Copia la selección. |
| Borrar | Elimina la selección. |
| Seleccionar todo / Deseleccionar todo | Todo o nada. |
| Seleccionar por color | Selecciona los objetos de un mismo hilo. |
| Seleccionar por tipo de puntada | Agrupa por corrida, satén, relleno… |
| Cerrar forma | Cierra un contorno abierto. |
| Invertir | Invierte el sentido de la forma. |
| Suavizar curvas | Reduce los vértices angulosos. |
| Transformar | Mover, escalar, girar e inclinar con valores. |
| Envolvente | Deforma la selección con una curva. |
| Mostrar | Filtra qué capas se ven. |
| Zoom / Pan | Navegación. |
| Vista anterior | Vuelve a la vista previa. |

### Ver

![Menú Ver](img/05-menu-ver.png)

| Elemento | Para qué sirve |
|---|---|
| Zoom + / Zoom − / Zoom 100 % | Niveles de acercamiento. |
| Ajustar a la ventana | Encaja todo el diseño. |
| Zoom a la selección / al bastidor | Encuadra la selección o el bastidor. |
| Pan | Modo de desplazamiento. |
| Mostrar cuadrícula | Rejilla de fondo. |
| Mostrar límite del bastidor (guía azul) | Cuadrado azul del bastidor. |
| Mostrar reglas y guías | Reglas y líneas de guía. |
| Mostrar puntadas | Puntos reales del bordado. |
| Mostrar nodos / ángulos / entrada-salida | Capas de control. |
| Mostrar orden y sentido de costura | Secuencia de cosido. |
| Orden de puntada… | Abre la ventana de secuencia. |
| Mostrar contornos / puntos de aguja / conectores / funciones / repeticiones | Capas de visualización. |
| Importar gráfico… | Imagen de referencia. |
| Mostrar vectores / Atenuar fondo / Mostrar producto / Mostrar bling / Voltear lentejuelas | Opciones de aspecto. |
| Ajustar (snap) / Unidades | Rejilla de ajuste y unidades (mm, pulgadas). |
| TrueView | Hilo grueso con sombra. |
| Dividir la ventana en dos vistas | Dos lienzos a la vez. |
| Vista 3D (prenda)… | Simulación sobre prenda. |
| Reproductor de puntadas… | Reproduce el bordado paso a paso. |
| Actualizar pantalla | Redibuja la ventana. |

### Diseño

![Menú Diseño](img/06-menu-diseno.png)

| Elemento | Para qué sirve |
|---|---|
| Propiedades del diseño… | Datos generales del diseño. |
| Seleccionar formato de máquina… | Formato de exportación por defecto. |
| Configuración de formato de máquina… | Ajustes finos del formato. |
| Auto tela… | Elige tejido y adapta densidad. |
| Auto bastidor… | Ajusta el bastidor al tamaño del diseño. |
| Colores de fondo y visualización… | Color de tela y de la interfaz. |
| Inicio y fin automáticos… | Remates y entradas automáticas. |
| Eliminar puntadas pequeñas… | Limpia puntadas sobrantes. |
| Repeticiones… | Patrón de repetición del diseño. |
| Hacer propiedades actuales / Aplicar propiedades actuales | Copia ajustes entre objetos. |
| Aplicar estilo | Aplica un estilo guardado. |
| Crear motivo… | Crea un motivo de relleno o contorno. |
| Crear división de programa… | Divide un diseño largo en paradas. |
| Crear letra… | Convierte un dibujo en letra. |
| Envolvente para lettering… | Texto sobre curva. |
| Editar curva de texto… | Ajusta la curva del texto. |
| Enderezar texto | Quita la deformación. |
| Rellenar con texto (imagen)… | Texto que rellena una forma. |
| Conformado por pincel… | Deforma con pincel. |
| Actualizar kerning… | Ajusta el espacio entre letras. |
| Crear forma/fijación de lentejuela… | Prepara lentejuelas. |
| Colorway | Gestiona combinaciones de hilos. |
| Hilos… | Editor de la paleta. |
| Fondo… | Color y textura de la tela. |

### Objeto

![Menú Objeto](img/07-menu-objeto.png)

| Elemento | Para qué sirve |
|---|---|
| Propiedades… | Abre los ajustes del objeto. |
| Color | Cambia el hilo del objeto. |
| Traer al frente / Enviar al fondo / Traer adelante / Enviar atrás | Orden de capas. |
| Grupo / Desagrupar | Agrupa o separa objetos. |
| Bloquear / Desbloquear todo | Protege objetos de cambios. |
| Ramificación / Redwork | Estilos de líneas ramificadas. |
| Aplicar unión más cercana | Une trazos próximos. |
| Descomponer | Separa un objeto compuesto. |
| Secuenciar | Orden de costura. |
| Alinear / Espaciar uniformemente / Mismo tamaño | Organización. |
| Dar forma | Conformado de contornos. |
| Eliminar solapamientos | Limpia cruces entre objetos. |
| Penetraciones / Taladros | Añade o quita perforaciones. |
| Convertir a | Cambia el tipo de objeto. |
| Invertir dirección | Cambia el sentido de la puntada. |

### Organizar

![Menú Organizar](img/08-menu-organizar.png)

| Elemento | Para qué sirve |
|---|---|
| Alinear | Alinea varios objetos (izquierda, centro, derecha, arriba, medio, abajo). |
| Distribuir | Reparte el espacio entre objetos. |
| Espaciar uniformemente | Huecos iguales. |
| Mismo tamaño | Iguala ancho, alto o ambos. |
| Traer al frente / Enviar al fondo / Traer adelante / Enviar atrás | Orden de capas. |
| Agrupar / Desagrupar | Grupo de objetos. |
| Bloquear / Desbloquear todo | Protección. |
| Espejo horizontal / vertical | Refleja la selección. |
| Fusión por espejo | Refleja y une los trazos que coinciden. |
| Girar 90° ↶ / ↷ | Giro rápido. |
| Inclinar +15° / −15° | Inclinación rápida. |
| Transformar con valores… | Mover, escalar, girar e inclinar con números. |

### Función

![Menú Función](img/09-menu-funcion.png)

| Elemento | Para qué sirve |
|---|---|
| Insertar parada | Detiene la máquina en ese punto (cambio de color o aplicación). |
| Insertar remate | Refuerza el principio o el final. |
| Insertar recorte | Ordena cortar el hilo. |
| Insertar puntada vacía / salto vacío | Añade una puntada o un salto sin costura. |
| Insertar función… / Borrar función / Editar función | Gestiona funciones entre puntadas. |
| Generar puntadas | Recompila los objetos a puntadas. |
| Selección de edición de puntadas | Activa la edición puntada a puntada. |
| Restaurar puntadas generadas | Descarta los cambios manuales de puntadas. |
| Procesar puntadas… | Limpia y optimiza la secuencia. |
| Reconocer objetos/contornos | Convierte puntadas en objetos editables. |
| Dividir objeto | Parte un objeto en dos. |
| Penetraciones / Taladros | Perforaciones y huecos. |

### Puntada

![Menú Puntada](img/10-menu-puntada.png)

| Elemento | Para qué sirve |
|---|---|
| Tipo de puntada | Cambia corrida, satén, relleno, flecos… |
| Ángulo de puntada | Fija el ángulo de las pasadas. |
| Densidad… | Separación entre pasadas. |
| Underlay automático | Puntada de base automática. |
| Compensación… | Corrige esquinas y giros. |
| Agujeros | Añade, quita o rellena huecos. |
| Desfases | Contornos paralelos. |
| Monograma y equipos | Textos especiales. |
| Efectos | E-stitch, Florentine, Irregular, Liquid, Flex division y quitar efecto. |
| Motivos | Motivos de puntada, relleno y contorno. |
| Eliminar puntadas pequeñas | Limpia puntadas de menos de un umbral. |
| Generar puntadas | Recompila el diseño. |

### Gráficos

![Menú Gráficos](img/11-menu-graficos.png)

| Elemento | Para qué sirve |
|---|---|
| Digitalización automática (PNG, JPG, WebP)… | Imagen → rellenos. |
| Importar gráfico… | Imagen de referencia. |
| **Importar vectorial (SVG, EPS, AI)…** | Dibujo vectorial → objetos editables. |
| Escanear gráfico… | Escáner como fuente. |
| Diseño inteligente instantáneo / Diseño inteligente… | Vectorización con ajustes. |
| Conservar objetos gráficos | Mantiene los objetos al reimportar. |
| Método de coincidencia de color | Cómo se asigna el hilo a cada color. |
| Preparar colores de bitmap / Recortar bitmap / Quitar recorte / Finalizar recorte | Retoque de la imagen. |
| Auto trazar a vectores (PNG, JPG, WebP)… | Traza contornos vectoriales. |
| Ajustar bitmap | Posición y tamaño de la imagen. |
| Foto-bordado (retrato)… | Retratos de 2–8 colores. |
| Photo Flash | Efecto fotográfico. |
| Añadir colores de bitmap | Suma colores a la paleta. |
| Lentejuelas | Relleno de lentejuelas. |

### Configuración

![Menú Configuración](img/12-menu-configuracion.png)

| Elemento | Para qué sirve |
|---|---|
| Hardware Setup (conexiones de máquina)… | Puertos, red y carpetas de envío. |
| Opciones… | Preferencias generales. |
| Administrar cartas de hilos… | Paletas de hilos. |
| Administrar telas automáticas… | Catálogo de tejidos. |
| Administrar estilos… | Estilos guardados. |
| Mis bastidores… | Medidas de bastidores. |
| Repeticiones… | Patrones de repetición. |
| Formato de exportación… | Formato por defecto. |
| Administrar motivos… | Motivos de relleno y contorno. |
| Administrar letras refinadas… | Fuentes y kerning. |
| Administrar formas/fijaciones de lentejuela… | Catálogo de lentejuelas. |
| Administrar alfabetos… | Alfabetos de lettering. |
| Convertir fuente TrueType… | Convierte una fuente en letras de bordado. |
| Connection Manager setup… | Conexiones múltiples. |
| Configuración de máquina de bling… | Máquinas de pedrería. |
| Calibrar pantalla… | Ajuste de escala del monitor. |
| Configuración de escáner… | Escáner. |
| Runtime de máquina… | Ejecución en la máquina. |

### Ventana

![Menú Ventana](img/13-menu-ventana.png)

| Elemento | Para qué sirve |
|---|---|
| Propiedades de objeto | Muestra u oculta el panel derecho. |
| Lista color-objeto | Lista de objetos por color. |
| Hilos | Paleta de hilos. |
| Clipart de bordado | Biblioteca de dibujos. |
| Nuevo grupo de pestañas… | Mete la pestaña activa en el primer grupo libre (máximo cinco). |
| Mover a grupo de pestañas | Submenú con Grupo 1–5 y Quitar del grupo para la pestaña activa. |
| Dividir ventana / Eliminar mosaico | Dos vistas del mismo documento o una sola. |
| Tema | Claro u oscuro. |
| Barras de herramientas | Muestra u oculta barras y grupos. |
| Dockers | Paneles acoplables. |
| Kiosco de lettering | Vista de lettering a pantalla completa. |
| Más ventanas… | Ventanas adicionales. |

Los grupos de pestañas y el mosaico se explican con detalle en
[Pestañas y grupos de trabajo](#pestañas-y-grupos-de-trabajo); la captura del
submenú **Mover a grupo de pestañas** está allí.

### Ayuda

![Menú Ayuda](img/14-menu-ayuda.png)

| Elemento | Para qué sirve |
|---|---|
| Temas de ayuda | Ayuda integrada. |
| Documentación (GitHub) | Abre la documentación del proyecto. |
| Cargar diseño de ejemplo | Carga un diseño de demostración. |
| Comprobar actualizaciones | Comprueba si hay una versión nueva. |
| Acerca de EmbroideryCraft… | Versión, licencia y créditos. |

---

## Atajos y gestos

| Acción | Cómo |
|---|---|
| Deshacer / Rehacer | `Ctrl+Z` / `Ctrl+Y` |
| Cortar / Copiar / Pegar | `Ctrl+X` / `Ctrl+C` / `Ctrl+V` |
| Seleccionar todo / Deseleccionar | `Ctrl+A` / `Esc` |
| Borrar selección | `Supr` |
| Mover en pasos de 1 mm | Mantener `Shift` al arrastrar |
| Mover en pasos de 10 mm | Mantener `Ctrl` al arrastrar |
| Acercar / alejar | Rueda del ratón |
| Desplazar el lienzo | Botón central del ratón, o herramienta Pan |
| Terminar una forma o línea | `Enter`, doble clic o clic derecho |
| Cancelar el dibujo en curso | `Esc` |
| Borrar el último punto | `Retroceso` |
| Abrir variantes de un grupo de herramientas | Clic derecho en el botón del grupo |

---

## Problemas frecuentes

**La ventana se ve negra o no arranca.**
Ocurre en equipos virtuales sin aceleración gráfica. El paquete oficial incluye
las librerías de render por software; si has copiado solo el `.exe`, vuelve a
usar la carpeta completa del ZIP.

**El instalador me dice que ya hay una versión.**
Es normal: compara la versión del paquete con la instalada y ofrece actualizar o
reparar. Tus diseños y ajustes no se borran.

**No encuentro el programa después de instalar.**
Busca “EmbroideryCraft” en el menú Inicio. En Windows también está en
*Aplicaciones instaladas* para desinstalarlo. En Linux, en el menú de
aplicaciones o en `~/.local/bin/embroiderycraft`.

**Un `.ai` no se importa.**
Está guardado en formato PDF. Ábrelo en Illustrator y guárdalo como SVG o EPS.

**La división por bastidores dice que no hay objetos.**
El diseño no tiene contornos editables. Usa **Función → Reconocer
objetos/contornos** o vuelve a dibujar las formas.

**El fondo de la imagen no desaparece del todo.**
Sube la tolerancia o pulsa directamente sobre las zonas que queden en la vista
previa: se borra toda la zona conectada de ese color.

**El bordado se ve raro en la vista 3D.**
La vista 3D es solo una simulación. Comprueba el diseño en 2D y usa el
reproductor de puntadas para revisar la secuencia.

---

## Desinstalar

### Windows

1. Abre **Configuración → Aplicaciones → Aplicaciones instaladas**.
2. Busca **EmbroideryCraft** y elige **Desinstalar**.
3. También puedes ejecutar **`Desinstalar EmbroideryCraft.exe`** desde la carpeta
   de instalación.

Se eliminan el programa y los accesos directos. Tus diseños guardados en otras
carpetas no se tocan.

### Linux

Ejecuta `./desinstalar.sh` desde la carpeta del paquete, o borra
`~/.local/bin/embroiderycraft` y el lanzador
`~/.local/share/applications/embroiderycraft.desktop`.

---

## Licencia y créditos

EmbroideryCraft se distribuye bajo **GPL-3.0-or-later**. Puedes usarlo, estudiarlo,
modificarlo y redistribuirlo con la misma licencia.

- Código y descargas: <https://github.com/edubox/EmbroideryCraft>
- Documentación técnica y notas de versión: carpeta `docs/` del repositorio.
- Formatos de archivo: especificaciones abiertas de la comunidad
  (por ejemplo, [pyembroidery](https://github.com/EmbroidePy/pyembroidery), MIT).
- Fuentes incluidas: Noto Sans, Noto Sans Bold y Noto Serif (SIL Open Font
  License).

Gracias por bordar con software libre.
