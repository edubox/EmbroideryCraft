# Tutorial de EmbroideryCraft

Guía práctica para crear, digitalizar y exportar un bordado con EmbroideryCraft.
Está pensada para leerse en orden la primera vez y para consultar secciones
sueltas después.

> Versión del documento: 1.0.0 · Licencia del programa: GPL-3.0-or-later

## 1. Instalación y arranque

### Windows

1. Descarga `EmbroideryCraft-<versión>-win64.zip` desde la página de releases.
2. Descomprime la carpeta completa (el `.exe` necesita las DLL de `mesa` que
   van a su lado).
3. Ejecuta `embroiderycraft.exe`. La primera vez Windows puede pedir permiso de
   red si vas a enviar diseños por LAN.

También existe un instalador por usuario dentro del ZIP. No requiere permisos
de administrador y crea el acceso directo en el menú Inicio.

### Linux

1. Descarga `EmbroideryCraft-<versión>-linux-x86_64.tar.gz`.
2. Descomprime y ejecuta `./instalar.sh` (copia el programa a
   `~/.local/bin` y añade la entrada de escritorio), o lanza el binario
   directamente.

### Qué es el rectángulo azul del arranque

Al abrir el programa aparece durante unos segundos una ventana vertical de
color azul marino con el logotipo, el nombre y la versión. Es la **pantalla de
presentación** (splash): una ventana sin marco, de 440 × 952 px, que se centra
sola y se cierra al pulsar o pasados unos 2,2 segundos. Mientras el sistema
prepara la primera imagen es normal ver el fondo azul liso un instante; no es
un error ni un diálogo oculto. Después se abre la pantalla **Comienzo**.

En equipos lentos el splash puede tardar algo más por la compilación de los
shaders de la tarjeta gráfica. Si el programa no llega a la pantalla Comienzo,
mira la consola: casi siempre es un problema de controladores OpenGL/Vulkan.

## 2. La pantalla Comienzo

- **Nuevo diseño**: crea un lienzo vacío y abre el editor.
- **Abiertos recientemente**: hasta cinco diseños con miniatura, formato, número
  de puntadas, tamaño y fecha. Un clic los vuelve a abrir.
- **Abrir otro diseño…**: abre el explorador de archivos.
- **Ver el proyecto en GitHub**: enlace al repositorio.

`Esc` en el editor vuelve a Comienzo. `Esc` en Comienzo muestra otra vez el
splash.

## 3. El editor de un vistazo

La ventana se divide en cinco zonas:

1. **Barra de menús** (12 menús) y pestañas de documentos.
2. **Filas de herramientas**: archivo/zoom, posición y transformación, colores.
3. **Paleta izquierda**: herramientas de dibujo agrupadas. Mantén pulsado (o haz
   clic derecho) sobre un grupo con triángulo para abrir la barra flotante.
4. **Lienzo**: cuadrícula, reglas en milímetros, origen y diseño. Rueda = zoom;
   botón central o herramienta Mano = desplazar.
5. **Docker derecho**: Propiedades, Lista color-objeto, Hilos y Clipart.

La **barra de estado** inferior muestra el puntero en mm, el zoom, el color y
mensajes de la última acción.

## 4. Crear un diseño nuevo

1. En Comienzo pulsa **Nuevo diseño**.
2. Elige el **bastidor** en `Diseño → Bastidores` (por ejemplo 100 × 100 mm o
   100 × 235 mm para el perfil Caydo).
3. Si vas a calcar una imagen, usa `Gráficos → Importar gráfico…` y ajusta su
   opacidad en el docker **Propiedades**. La imagen es solo una referencia: no
   se convierte en puntadas.
4. Dibuja o digitaliza el bordado (secciones 5 a 8).
5. Revisa el orden con el **reproductor**, comprueba la secuencia en
   `Objeto → Secuenciar → Orden de puntada…` y ajústala si hace falta.
6. Guarda el proyecto y exporta el formato de tu máquina.

## 5. Dibujar formas

En la paleta izquierda:

- **Relleno**: pulsa y arrastra para definir la caja; el relleno se genera con
  líneas paralelas.
- **Satén**: crea columnas de puntada satinada; ajusta el ancho en la cinta
  contextual.
- **Corrida / Triple / Bean**: líneas y contornos.
- **Formas**: rectángulo, elipse, polígono, estrella, corazón, etc.
- **Mano alzada abierta/cerrada**: dibujo libre punto a punto.
- **Flecos**: línea de anclaje y satén hacia un lado (faux chenille).

Con una forma seleccionada, la cinta **Opciones** y el docker **Propiedades**
permiten cambiar densidad, ángulo, ancho de satén, margen, unión, contorno,
relleno y color. Shift ajusta a pasos de 1 mm; Ctrl, de 10 mm.

### Rellenos y contornos

- La densidad del relleno se mide en mm entre pasadas (menos mm = más denso).
- El **underlay** (puntada de base) se activa en las opciones de relleno y evita
  que la tela se hunda.
- La **compensación de tracción** expande o encoge el relleno para compensar la
  tela.
- Las paletas **Contornos** y **Rellenos** aplican 12 motivos procedurales a la
  selección (tatami, cruzado, diagonal, etc.).

## 6. Letras y tipografías

### Texto normal

1. Elige la herramienta **Lettering** (A).
2. En la cinta elige fuente, altura, espaciado y si quieres satén.
3. Haz clic en el lienzo y escribe.

El texto se puede editar después en Propiedades (contenido, tamaño, fuente,
ángulo, línea base, deformación). `Función → Letras refinadas…` abre el panel de
kerning manual: escribe dos letras y el ajuste en mm para acercarlas o
separarlas.

### Fuentes TTF/OTF del sistema

Además de las tres fuentes incluidas (Noto Sans, Noto Sans Negrita y Noto
Serif), EmbroideryCraft lista las tipografías **TTF y OTF instaladas en el
sistema**. El selector tiene un buscador: escribe parte del nombre para
filtrar.

- La primera vez que se abre el selector se recorren las carpetas de fuentes
  (`C:\Windows\Fonts`, `%LOCALAPPDATA%\Microsoft\Windows\Fonts` en Windows;
  `/usr/share/fonts`, `~/.fonts`, etc. en Linux).
- Cada archivo se lee solo cuando se usa: el arranque no se ralentiza.
- Al compilar, los contornos del glifo se convierten en relleno o satén igual
  que las fuentes incluidas.
- Si una fuente no aparece, comprueba que el archivo sea TTF/OTF válido y no una
  fuente de colección (`.ttc`).

### Monogramas y equipos

`Función → Monograma…` crea iniciales con marco; `Equipos` coloca una lista de
nombres (uno por línea) con la misma fuente y altura.

## 7. Digitalización automática de imágenes

Convierte un dibujo (PNG, JPG o WebP) en formas de relleno.

1. `Gráficos → Digitalización automática…`.
2. **Elegir imagen…**. La miniatura muestra cómo quedará.
3. Ajusta:
   - **Ancho del diseño** en mm.
   - **Área mínima**: descarta manchas pequeñas.
   - **Simplificar**: suaviza los contornos.
   - **Umbral de blanco**: cuánto blanco se ignora.
   - **Transparencia mínima**.
   - **Quitar fondo**: elimina solo el fondo conectado con el borde; los blancos
     interiores se conservan. La tolerancia controla cuántos tonos similares se
     recortan.
4. Pulsa **Trazar como rellenos**.

Cada zona de color se convierte en un relleno con el hilo más cercano de la
paleta. Los objetos quedan seleccionados para retocarlos. La imagen ya no deja
un contorno de guía: si borras las piezas, el lienzo queda limpio.

> Si el resultado tiene demasiadas piezas, sube el área mínima o simplifica más.

## 8. Foto-bordado (retrato)

Convierte una fotografía en un retrato bordado con **pocos colores** y
**densidad variable**: las sombras se cosen más juntas y las luces más
separadas, de modo que el tono se lee a distancia.

1. `Gráficos → Foto-bordado (retrato)…`.
2. **Elegir foto…** (mejor un retrato con fondo sencillo y buena luz).
3. Ajusta:
   - **Colores**: escala de grises o de 2 a 8 colores.
   - **Bandas de luz**: 1–4 niveles de luminancia; cada banda usa una densidad.
   - **Densidad en sombras / luces**: separación de las pasadas (0,25–1,6 mm).
   - **Ángulo del relleno** y **ancho del bordado**.
   - **Conservar huecos interiores** para ojos, fondo y zonas claras.
   - En **Ajustes avanzados**, área mínima, simplificación y máximo de formas.
4. **Analizar** indica cuántas formas saldrían sin tocar el diseño.
5. **Bordar la foto** crea los rellenos. Deshacer (Ctrl+Z) revierte todo.

Consejos:

- Empieza con 4 colores y 2 bandas; sube si falta detalle.
- Un máximo de 220 formas mantiene el archivo ágil.
- Para retratos grandes, sube el ancho y baja el área mínima.
- Si el fondo sale bordado, recorta la foto antes o desactiva «Conservar huecos»
  solo cuando el fondo sea parte del motivo.

## 9. Hilos, colorways y catálogos

- El contador de colores de la barra y la lista **color-objeto** muestran los
  hilos usados.
- **Hilos** permite buscar por código o nombre en las cartas incluidas
  (Isacord, Madeira, Sulky y la paleta propia).
- Un **colorway** es una combinación de hilos. Cambia el activo para ver el
  diseño con otra gama; duplícalo para conservar variantes.
- Al exportar se usa el colorway activo para los mapas de color.

## 10. Edición

- **Seleccionar**: clic o lazo. Shift añade a la selección.
- **Reforma**: arrastra nodos, doble clic inserta, clic derecho borra. Las curvas
  Bézier se editan con sus tiradores.
- **Transformar**: posición, tamaño, escala, giro e inclinación numéricos en la
  fila 2; también `Objeto → Transformar…`.
- **Alinear / distribuir / mismo tamaño** en el menú Objeto.
- **Agujeros**: añadir o quitar huecos interiores en rellenos.
- **Secuenciar**: `Objeto → Secuenciar` ordena las puntadas para minimizar
  saltos.
- **Orden y sentido de costura**: `Objeto → Secuenciar → Orden de puntada…`
  abre una ventana con la secuencia real (la máquina cose de arriba abajo).
  Desde ahí puedes seleccionar un objeto, subirlo o bajarlo un puesto, llevarlo
  al inicio o al final e **invertir su sentido** (empezar por el otro extremo).
  La casilla «Mostrar números, flechas y saltos en el lienzo» dibuja el número
  de entrada de cada objeto, una flecha con el sentido, un aro en la salida y un
  conector discontinuo con la distancia de cada salto. **Comprobar** valida la
  secuencia: avisa de saltos mayores de 12 mm y de objetos vacíos, e indica
  cuáles conviene acercar o invertir. Los botones «Por orden de selección»,
  «Unión más cercana» y «Por color» aplican los automatismos. También hay
  accesos en `Ver → Mostrar` y en la cinta de Opciones (↑, ↓ y «Orden…»).
- **Deshacer/Rehacer**: Ctrl+Z / Ctrl+Y. Guardar un proyecto limpia el historial.

## 11. Simulación y revisión

- **TrueView 2.5D** (Ventana → TrueView o menú Ver) dibuja el hilo con volumen y
  sombreado.
- El **reproductor de puntadas** recorre el diseño puntada a puntada, con
  velocidad y barra de progreso.
- Las capas de visualización permiten ocultar puntadas, nodos, vectores,
  ángulos de puntada, entradas/salidas y el orden y sentido de costura.

## 12. Guardar y exportar

- **Guardar** escribe el diseño en el formato de máquina activo (DST, EXP, PES,
  JEF, VP3, XXX, SEW, PCS o U01). Todavía no hay un formato de proyecto nativo:
  conserva también una copia en el formato que mejor preserve colores.
- **Exportar** ofrece DST, EXP, PES, JEF, VP3, XXX, SEW, PCS/PCQ/PCD, U01 y,
  según el formato, lectura de PEC/HUS/SHV.
- **Exportar para Caydo (PES + DST + EXP)…** escribe los tres archivos con
  nombres FAT 8.3 y avisa si el diseño no cabe en el campo 100 × 100 o
  100 × 235 mm.
- **Imprimir** abre la vista previa real; desde ahí puedes imprimir o guardar
  PNG/SVG.
- **Generar salidas** crea PNG, SVG y DST en una carpeta de una sola vez.

## 13. Enviar a la máquina

1. `Configuración → Hardware Setup…` y crea una conexión: puerto serie
   (9600/38400, 8N1), TCP/LAN, carpeta vigilada/USB o simulador.
2. `Archivo → Enviar a máquina…` o el botón de la barra.
3. Elige el formato de la conexión y confirma. La barra muestra el progreso y
   permite **Cancelar** sin bloquear la interfaz.

El envío es no bloqueante: puedes seguir editando mientras se transmite. La
cola de trabajos guarda el estado de cada diseño.

## 14. Atajos útiles

| Atajo | Acción |
|---|---|
| Ctrl+N / Ctrl+O / Ctrl+S | Nuevo / Abrir / Guardar |
| Ctrl+Z / Ctrl+Y | Deshacer / Rehacer |
| Ctrl+C / Ctrl+V / Ctrl+X | Copiar / Pegar / Cortar |
| Supr | Borrar selección |
| Ctrl+A | Seleccionar todo |
| Rueda | Zoom |
| Botón central / Mano | Desplazar |
| Shift al dibujar | Ajuste de 1 mm |
| Ctrl al dibujar | Ajuste de 10 mm |
| Esc | Cancelar / volver a Comienzo |

## 15. Problemas frecuentes

**Veo un rectángulo azul al arrancar.** Es el splash; se cierra solo o con un
clic. Si se queda más de 10 s, revisa los controladores gráficos.

**Al borrar la digitalización queda el contorno del dibujo.** Corregido: la
digitalización ya no deja vectores de guía. Si usas una versión anterior,
desactiva `Ver → Mostrar vectores`.

**Mi fuente del sistema no aparece.** Comprueba que sea `.ttf`/`.otf` (no
`.ttc`) y que esté instalada para el usuario actual. Reinicia el programa tras
instalarla.

**El diseño no cabe en el bastidor.** El perfil Caydo avisa al exportar. Cambia
el bastidor o gira el diseño; el aviso tiene en cuenta el giro.

**El archivo PES sale con los colores cambiados.** Es normal: PES guarda una
tabla de hilos limitada. Usa el mapa de color del formato o exporta también
DST/EXP.

**La aguja no recibe nada.** Verifica el puerto, la velocidad y el handshake en
Hardware Setup; prueba primero con el simulador.

## 16. Flujo recomendado

1. Nuevo diseño y bastidor.
2. Importar referencia (opcional).
3. Digitalizar o dibujar las formas.
4. Añadir letras con la fuente elegida.
5. Ordenar y revisar con el simulador.
6. Asignar hilos y colorway.
7. Guardar el proyecto.
8. Exportar el formato de la máquina y enviarlo.

Con esto tienes el ciclo completo: de una idea o una foto a un archivo listo
para coser.
