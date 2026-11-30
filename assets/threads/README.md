# Cartas de hilos

Estos CSV alimentan la carta de hilos y el docker Hilos de EmbroideryCraft.
Formato: `brand,line,code,name,hex,r,g,b,lab_l,lab_a,lab_b,family,url`.

## Origen y licencia

- Datos descargados de **Thread Color Match** (<https://threadcolormatch.com/data/>),
  publicados bajo **CC BY 4.0**. Atribución requerida: «Thread Color Match»
  con enlace a <https://threadcolormatch.com/>.
- Las cartas de hilo de máquina proceden de **Ink/Stitch**
  (<https://github.com/inkstitch/inkstitch>) bajo **GPL-3.0**.
- Los colores DMC (no incluidos aquí) proceden de **MakeBead** bajo CC BY 4.0.

Los códigos y nombres comerciales pertenecen a sus fabricantes. Thread Color
Match es independiente y no está afiliado a Isacord, Madeira, Sulky ni a las
demás marcas. Los colores en pantalla son aproximados: para trabajo crítico hay
que comprobar la carta física.

## Actualizar o añadir cartas

1. Descarga el CSV de Thread Color Match (o genera uno con el mismo formato).
2. Guárdalo en esta carpeta.
3. Añade una entrada en `RAW` de `src/threads.rs` con el nombre visible y
   `include_str!("../assets/threads/archivo.csv")`.
4. Conserva la cabecera: el parser lee `code` (columna 3), `name` (4) y
   `r`,`g`,`b` (6–8).
