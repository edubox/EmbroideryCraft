#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Crea un paquete portable de EmbroideryCraft para Linux x86_64.
#
# Uso:
#   ./scripts/empaquetar-linux.sh
#   ./scripts/empaquetar-linux.sh --no-build
#   ./scripts/empaquetar-linux.sh --out-dir /tmp/ec
#
# El resultado queda en dist/EmbroideryCraft-<version>-linux-x86_64.tar.gz

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

build=1
out_dir="dist"
while [ $# -gt 0 ]; do
    case "$1" in
        --no-build) build=0; shift ;;
        --out-dir) out_dir="${2:?falta la ruta de --out-dir}"; shift 2 ;;
        -h|--help)
            sed -n '2,12p' "$0"
            exit 0
            ;;
        *)
            echo "Opcion desconocida: $1" >&2
            exit 2
            ;;
    esac
done

version="$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
if [ -z "$version" ]; then
    echo "No se pudo leer la version de Cargo.toml" >&2
    exit 1
fi
name="EmbroideryCraft-$version-linux-x86_64"
dest="$out_dir/$name"

if [ "$build" = 1 ]; then
    echo "Compilando release..."
    cargo build --release
fi

exe="target/release/embroiderycraft"
if [ ! -x "$exe" ]; then
    echo "No existe $exe. Ejecuta sin --no-build para compilarlo." >&2
    exit 1
fi

rm -rf "$dest" "$dest.tar.gz"
mkdir -p "$dest"

install -m 755 "$exe" "$dest/embroiderycraft"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$dest/embroiderycraft" 2>/dev/null || true
fi

for f in LICENSE README.md README.es.md THIRD-PARTY-LICENSES.md THIRD-PARTY-LICENSES.yaml; do
    [ -f "$f" ] && cp "$f" "$dest/"
done
[ -d docs ] && cp -R docs "$dest/docs"

icon="assets/brand/embroiderycraft-svg/icon.png"
if [ -f "$icon" ]; then
    install -m 644 "$icon" "$dest/embroiderycraft.png"
fi

cat > "$dest/embroiderycraft.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=EmbroideryCraft
GenericName=Embroidery Digitizer
Comment=Editor y visor de bordados
Exec=embroiderycraft %f
TryExec=embroiderycraft
Icon=embroiderycraft
Terminal=false
Categories=Graphics;Office;
EOF

cat > "$dest/instalar.sh" <<'EOF'
#!/usr/bin/env bash
# Instala EmbroideryCraft en ~/.local (sin root). Usa PREFIX para cambiarlo.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
prefix="${PREFIX:-$HOME/.local}"
icons="$prefix/share/icons/hicolor/512x512/apps"
apps="$prefix/share/applications"

mkdir -p "$prefix/bin" "$icons" "$apps"
install -m 755 "$here/embroiderycraft" "$prefix/bin/embroiderycraft"
if [ -f "$here/embroiderycraft.png" ]; then
    install -m 644 "$here/embroiderycraft.png" "$icons/embroiderycraft.png"
fi
sed "s|^Exec=embroiderycraft|Exec=\"$prefix/bin/embroiderycraft\"|" \
    "$here/embroiderycraft.desktop" > "$apps/embroiderycraft.desktop"
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$apps" >/dev/null 2>&1 || true
fi

echo "EmbroideryCraft instalado en $prefix"
echo "Ejecuta: $prefix/bin/embroiderycraft"
EOF

cat > "$dest/desinstalar.sh" <<'EOF'
#!/usr/bin/env bash
# Quita la instalacion por usuario creada por instalar.sh.
set -euo pipefail

prefix="${PREFIX:-$HOME/.local}"
rm -f "$prefix/bin/embroiderycraft"
rm -f "$prefix/share/icons/hicolor/512x512/apps/embroiderycraft.png"
rm -f "$prefix/share/applications/embroiderycraft.desktop"
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
fi
echo "EmbroideryCraft desinstalado de $prefix"
EOF

chmod +x "$dest/instalar.sh" "$dest/desinstalar.sh"

tar -C "$out_dir" -czf "$dest.tar.gz" "$name"

size="$(du -h "$dest.tar.gz" | cut -f1)"
echo
echo "Paquete creado: $dest.tar.gz ($size)"
echo "Contenido:"
ls -1 "$dest"
