//! Lectura del contenedor `.EMB` para extraer su vista previa.
//!
//! Un `.EMB` es un archivo compuesto OLE2 (CFB) con varios streams. **No
//! guarda una lista de puntadas**: es un formato de digitalización que almacena
//! objetos (satén, relleno, lettering) y deja que el programa los convierta en
//! puntadas al abrir. Por eso no se puede cargar como diseño editable.
//!
//! Lo que sí trae es `TRUEVIEW_ICON`: la simulación del diseño como un JPEG
//! (256×256 en las muestras), guardado como `[u32 tamaño][flujo zlib]`. Se usa
//! como imagen de referencia para digitalizar encima o para trazar
//! automáticamente.

use crate::i18n::t;
use std::io::Read;

/// Firma de un archivo compuesto OLE2.
const MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const FREE_SECTOR: u32 = 0xFFFF_FFFF;
const END_OF_CHAIN: u32 = 0xFFFF_FFFE;

/// Tope de seguridad al descomprimir: una vista previa nunca es tan grande.
const MAX_PREVIEW: u64 = 32 * 1024 * 1024;

/// ¿Los bytes empiezan como un archivo compuesto OLE2 (lo que usa `.EMB`)?
pub fn is_emb(data: &[u8]) -> bool {
    data.len() >= 512 && data.starts_with(&MAGIC)
}

/// Extrae la vista previa del diseño (bytes de un JPEG u otro formato de
/// imagen, tal como están guardados) del stream `TRUEVIEW_ICON`.
pub fn preview(data: &[u8]) -> Result<Vec<u8>, String> {
    let cfb = CompoundFile::open(data)?;
    let raw = cfb
        .stream("TRUEVIEW_ICON")?
        .ok_or_else(|| t("el .EMB no trae vista previa (falta TRUEVIEW_ICON)").to_string())?;
    inflate_envelope(&raw)
}

// ---------------------------------------------------------------------------
// Contenedor OLE2 de solo lectura
// ---------------------------------------------------------------------------

struct DirEntry {
    name: String,
    kind: u8,
    start: u32,
    size: u64,
}

struct CompoundFile<'a> {
    data: &'a [u8],
    sector: usize,
    mini_sector: usize,
    cutoff: usize,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    directory: Vec<u8>,
    mini_stream: Vec<u8>,
}

impl<'a> CompoundFile<'a> {
    fn open(data: &'a [u8]) -> Result<Self, String> {
        if !is_emb(data) {
            return Err(t("el archivo no es un contenedor OLE2").into());
        }
        let shift = le16(data, 0x1E)? as usize;
        let mini_shift = le16(data, 0x20)? as usize;
        if !(7..=16).contains(&shift) || !(4..=shift).contains(&mini_shift) {
            return Err(t("contenedor OLE2 con tamaños de sector no válidos").into());
        }
        let sector = 1usize << shift;
        let mini_sector = 1usize << mini_shift;
        let dir_start = le32(data, 0x30)?;
        let cutoff = le32(data, 0x38)? as usize;
        let minifat_start = le32(data, 0x3C)?;
        let difat_start = le32(data, 0x44)?;

        // Sectores que contienen la tabla FAT: los 109 del encabezado y los
        // que cuelgan de la cadena DIFAT.
        let mut fat_sectors = Vec::new();
        for i in 0..109 {
            let s = le32(data, 0x4C + i * 4)?;
            if s == FREE_SECTOR {
                break;
            }
            fat_sectors.push(s);
        }
        let mut next = difat_start;
        let mut pasos = 0usize;
        while next != END_OF_CHAIN && next != FREE_SECTOR {
            if pasos >= 10_000 {
                return Err(t("cadena DIFAT demasiado larga").into());
            }
            pasos += 1;
            let bytes = sector_bytes(data, sector, sector, next)?;
            let por_sector = sector / 4;
            if por_sector < 2 {
                return Err(t("sector demasiado pequeño para la tabla DIFAT").into());
            }
            for i in 0..por_sector - 1 {
                let s = le32(bytes, i * 4)?;
                if s != FREE_SECTOR {
                    fat_sectors.push(s);
                }
            }
            next = le32(bytes, (por_sector - 1) * 4)?;
        }

        let mut fat = Vec::new();
        for &s in &fat_sectors {
            let bytes = sector_bytes(data, sector, sector, s)?;
            for i in 0..sector / 4 {
                fat.push(le32(bytes, i * 4)?);
            }
        }

        let directory = chain_bytes(data, sector, sector, &fat, dir_start, data.len())?;
        let entries = dir_entries(&directory);
        let root = entries
            .iter()
            .find(|e| e.kind == 5)
            .ok_or_else(|| t("contenedor OLE2 sin entrada raíz").to_string())?;
        // El mini stream guarda los streams de menos de `cutoff` bytes.
        let mini_stream = if root.size > 0 && root.start != END_OF_CHAIN && root.start != FREE_SECTOR
        {
            let tope = usize::try_from(root.size).unwrap_or(usize::MAX).min(data.len());
            let mut bytes = chain_bytes(data, sector, sector, &fat, root.start, tope)?;
            bytes.truncate(tope);
            bytes
        } else {
            Vec::new()
        };

        let mini_fat = if minifat_start != END_OF_CHAIN && minifat_start != FREE_SECTOR {
            let bytes = chain_bytes(data, sector, sector, &fat, minifat_start, data.len())?;
            bytes
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        } else {
            Vec::new()
        };

        Ok(Self {
            data,
            sector,
            mini_sector,
            cutoff,
            fat,
            mini_fat,
            directory,
            mini_stream,
        })
    }

    fn stream(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let entry = dir_entries(&self.directory)
            .into_iter()
            .find(|e| e.kind == 2 && e.name.eq_ignore_ascii_case(name));
        let Some(entry) = entry else {
            return Ok(None);
        };
        let size = usize::try_from(entry.size)
            .map_err(|_| t("el stream declarado es demasiado grande").to_string())?;
        if size == 0 {
            return Ok(Some(Vec::new()));
        }
        if size > self.data.len() {
            return Err(t("el stream declarado es mayor que el archivo").into());
        }
        let bytes = if size < self.cutoff {
            chain_bytes(
                &self.mini_stream,
                self.mini_sector,
                0,
                &self.mini_fat,
                entry.start,
                size,
            )?
        } else {
            chain_bytes(
                self.data,
                self.sector,
                self.sector,
                &self.fat,
                entry.start,
                size,
            )?
        };
        if bytes.len() != size {
            return Err(t("el stream del contenedor está truncado").into());
        }
        Ok(Some(bytes))
    }
}

fn dir_entries(directory: &[u8]) -> Vec<DirEntry> {
    let mut out = Vec::new();
    for bloque in directory.chunks_exact(128) {
        let name_len = u16::from_le_bytes([bloque[0x40], bloque[0x41]]) as usize;
        let kind = bloque[0x42];
        if kind == 0 || name_len < 2 || name_len > 64 {
            continue;
        }
        let units: Vec<u16> = bloque[..name_len - 2]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        out.push(DirEntry {
            name: String::from_utf16_lossy(&units),
            kind,
            start: u32::from_le_bytes([bloque[0x74], bloque[0x75], bloque[0x76], bloque[0x77]]),
            size: u64::from_le_bytes([
                bloque[0x78],
                bloque[0x79],
                bloque[0x7A],
                bloque[0x7B],
                bloque[0x7C],
                bloque[0x7D],
                bloque[0x7E],
                bloque[0x7F],
            ]),
        });
    }
    out
}

/// Devuelve el sector `id` (puede venir recortado si el archivo termina justo
/// al final del último sector). `base` es el desplazamiento del primer sector:
/// el tamaño de sector para un contenedor normal (el encabezado ocupa el
/// sector -1) y 0 para el mini stream, que empieza en su primer byte.
fn sector_bytes(data: &[u8], sector: usize, base: usize, id: u32) -> Result<&[u8], String> {
    let inicio = (id as usize)
        .checked_mul(sector)
        .and_then(|o| o.checked_add(base))
        .ok_or_else(|| "sector fuera del archivo".to_string())?;
    if inicio >= data.len() {
        return Err(t("sector fuera del archivo").into());
    }
    let fin = (inicio + sector).min(data.len());
    Ok(&data[inicio..fin])
}

/// Recorre una cadena de sectores y devuelve sus bytes (como mucho `max`).
fn chain_bytes(
    data: &[u8],
    sector: usize,
    base: usize,
    table: &[u32],
    start: u32,
    max: usize,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cur = start;
    let mut pasos = 0usize;
    while cur != END_OF_CHAIN && cur != FREE_SECTOR {
        if cur as usize >= table.len() {
            return Err(t("cadena de sectores fuera de la tabla").into());
        }
        if pasos >= 1_000_000 {
            return Err(t("cadena de sectores demasiado larga").into());
        }
        pasos += 1;
        let bytes = sector_bytes(data, sector, base, cur)?;
        let resta = max.saturating_sub(out.len());
        if resta == 0 {
            break;
        }
        out.extend_from_slice(&bytes[..resta.min(bytes.len())]);
        cur = table[cur as usize];
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Flujo zlib de la vista previa
// ---------------------------------------------------------------------------

/// La vista previa se guarda como `[u32 tamaño sin comprimir][flujo zlib]`.
/// Algunas versiones podrían guardar solo el flujo zlib: se aceptan las dos.
fn inflate_envelope(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() > 8 && bytes[4] == 0x78 {
        let declared = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64;
        if let Ok(out) = inflate(&bytes[4..]) {
            if out.len() as u64 == declared {
                return Ok(out);
            }
        }
    }
    inflate(bytes).map_err(|_| t("la vista previa del .EMB está dañada").to_string())
}

fn inflate(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = flate2::read::ZlibDecoder::new(bytes);
    let mut out = Vec::new();
    z.by_ref()
        .take(MAX_PREVIEW)
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    if out.is_empty() {
        return Err(t("el flujo de la vista previa está vacío").into());
    }
    Ok(out)
}

fn le16(data: &[u8], o: usize) -> Result<u16, String> {
    data.get(o..o + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| t("contenedor OLE2 truncado").to_string())
}

fn le32(data: &[u8], o: usize) -> Result<u32, String> {
    data.get(o..o + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| t("contenedor OLE2 truncado").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Marca de un sector que contiene la propia tabla FAT.
    const FAT_SECTOR: u32 = 0xFFFF_FFFD;

    /// Bytes poco comprimibles para que el stream supere el corte del mini stream.
    fn ruido(n: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(n);
        let mut x = 0x1234_5678u32;
        for _ in 0..n {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            v.push((x >> 16) as u8);
        }
        v
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).expect("comprimir");
        enc.finish().expect("terminar")
    }

    fn envelope(payload: &[u8]) -> Vec<u8> {
        let mut out = (payload.len() as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&zlib(payload));
        out
    }

    fn poner_u32(buf: &mut [u8], i: usize, v: u32) {
        buf[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn entrada_dir(buf: &mut [u8], slot: usize, nombre: &str, kind: u8, start: u32, size: u64) {
        let e = &mut buf[slot * 128..(slot + 1) * 128];
        let units: Vec<u16> = nombre.encode_utf16().collect();
        for (i, u) in units.iter().enumerate() {
            e[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        let largo = ((units.len() + 1) * 2) as u16;
        e[0x40..0x42].copy_from_slice(&largo.to_le_bytes());
        e[0x42] = kind;
        e[0x43] = 1;
        for o in [0x44, 0x48, 0x4C] {
            e[o..o + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        }
        e[0x74..0x78].copy_from_slice(&start.to_le_bytes());
        e[0x78..0x80].copy_from_slice(&size.to_le_bytes());
    }

    fn cabecera(file: &mut [u8], nfat: u32, dir: u32, minifat: u32) {
        file[..8].copy_from_slice(&MAGIC);
        file[0x18..0x1A].copy_from_slice(&0x003Eu16.to_le_bytes());
        file[0x1E..0x20].copy_from_slice(&9u16.to_le_bytes());
        file[0x20..0x22].copy_from_slice(&6u16.to_le_bytes());
        file[0x2C..0x30].copy_from_slice(&nfat.to_le_bytes());
        file[0x30..0x34].copy_from_slice(&dir.to_le_bytes());
        file[0x38..0x3C].copy_from_slice(&4096u32.to_le_bytes());
        file[0x3C..0x40].copy_from_slice(&minifat.to_le_bytes());
        file[0x44..0x48].copy_from_slice(&END_OF_CHAIN.to_le_bytes());
        for i in 0..109 {
            let o = 0x4C + i * 4;
            file[o..o + 4].copy_from_slice(&FREE_SECTOR.to_le_bytes());
        }
        file[0x4C..0x50].copy_from_slice(&0u32.to_le_bytes());
    }

    /// Contenedor con un stream grande, guardado en sectores normales.
    fn contenedor_grande(nombre: &str, contenido: &[u8]) -> Vec<u8> {
        assert!(contenido.len() >= 4096);
        let sectores = contenido.len().div_ceil(512);
        let n = 2 + sectores; // 0 = FAT, 1 = directorio, 2.. = datos
        let mut file = vec![0u8; (n + 1) * 512];
        cabecera(&mut file, 1, 1, END_OF_CHAIN);

        let mut fat = vec![0u8; 512];
        poner_u32(&mut fat, 0, FAT_SECTOR);
        poner_u32(&mut fat, 1, END_OF_CHAIN);
        for i in 0..sectores {
            let s = 2 + i;
            let fin = if i + 1 == sectores {
                END_OF_CHAIN
            } else {
                (s + 1) as u32
            };
            poner_u32(&mut fat, s, fin);
        }
        for i in n..128 {
            poner_u32(&mut fat, i, FREE_SECTOR);
        }
        file[512..1024].copy_from_slice(&fat);

        let mut dir = vec![0u8; 512];
        entrada_dir(&mut dir, 0, "Root Entry", 5, END_OF_CHAIN, 0);
        entrada_dir(&mut dir, 1, nombre, 2, 2, contenido.len() as u64);
        file[1024..1536].copy_from_slice(&dir);
        file[1536..1536 + contenido.len()].copy_from_slice(contenido);
        file
    }

    /// Contenedor con un stream pequeño, guardado en el mini stream.
    fn contenedor_mini(nombre: &str, contenido: &[u8]) -> Vec<u8> {
        assert!(contenido.len() < 4096);
        let mini_sectores = contenido.len().div_ceil(64);
        let mini_bytes = mini_sectores * 64;
        let sectores_mini = mini_bytes.div_ceil(512);
        // 0 = FAT, 1 = directorio, 2 = mini FAT, 3.. = mini stream
        let total = 3 + sectores_mini;
        let mut file = vec![0u8; (total + 1) * 512];
        cabecera(&mut file, 1, 1, 2);

        let mut fat = vec![0u8; 512];
        poner_u32(&mut fat, 0, FAT_SECTOR);
        poner_u32(&mut fat, 1, END_OF_CHAIN);
        poner_u32(&mut fat, 2, END_OF_CHAIN);
        for i in 0..sectores_mini {
            let s = 3 + i;
            let fin = if i + 1 == sectores_mini {
                END_OF_CHAIN
            } else {
                (s + 1) as u32
            };
            poner_u32(&mut fat, s, fin);
        }
        for i in total..128 {
            poner_u32(&mut fat, i, FREE_SECTOR);
        }
        file[512..1024].copy_from_slice(&fat);

        let mut dir = vec![0u8; 512];
        entrada_dir(&mut dir, 0, "Root Entry", 5, 3, mini_bytes as u64);
        entrada_dir(&mut dir, 1, nombre, 2, 0, contenido.len() as u64);
        file[1024..1536].copy_from_slice(&dir);

        let mut minifat = vec![0u8; 512];
        for i in 0..mini_sectores {
            let fin = if i + 1 == mini_sectores {
                END_OF_CHAIN
            } else {
                (i + 1) as u32
            };
            poner_u32(&mut minifat, i, fin);
        }
        for i in mini_sectores..128 {
            poner_u32(&mut minifat, i, FREE_SECTOR);
        }
        file[1536..2048].copy_from_slice(&minifat);
        file[2048..2048 + contenido.len()].copy_from_slice(contenido);
        file
    }

    #[test]
    fn extrae_la_vista_previa_de_sectores_normales() {
        let imagen = envelope(&ruido(5000));
        let cont = contenedor_grande("TRUEVIEW_ICON", &imagen);
        assert!(is_emb(&cont));
        assert_eq!(preview(&cont).expect("vista previa").len(), 5000);
    }

    #[test]
    fn extrae_la_vista_previa_del_mini_stream() {
        let original = ruido(1500);
        let cont = contenedor_mini("TRUEVIEW_ICON", &envelope(&original));
        assert_eq!(preview(&cont).expect("vista previa"), original);
    }

    #[test]
    fn acepta_un_flujo_zlib_sin_cabecera_de_tamano() {
        let original = ruido(1200);
        let cont = contenedor_mini("TRUEVIEW_ICON", &zlib(&original));
        assert_eq!(preview(&cont).expect("vista previa"), original);
    }

    #[test]
    fn avisa_si_falta_la_vista_previa() {
        let cont = contenedor_mini("DESIGN_ICON", &envelope(&ruido(300)));
        let error = preview(&cont).expect_err("sin TRUEVIEW_ICON");
        assert!(error.contains("TRUEVIEW_ICON"), "{error}");
    }

    #[test]
    fn rechaza_un_archivo_que_no_es_ole2() {
        assert!(!is_emb(b"no soy un emb"));
        assert!(preview(b"no soy un emb").is_err());
    }
}
