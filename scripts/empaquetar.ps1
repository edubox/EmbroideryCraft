# SPDX-License-Identifier: GPL-3.0-or-later
# Crea un paquete portable de EmbroideryCraft para Windows x64.
#
# Uso:
#   .\scripts\empaquetar.ps1
#   .\scripts\empaquetar.ps1 -NoBuild
#   .\scripts\empaquetar.ps1 -WithMesa     # incluye las DLLs de Mesa/llvmpipe
#
# El resultado queda en dist\EmbroideryCraft-<version>-win64.zip

param(
    [switch]$NoBuild,
    [switch]$WithMesa,
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargoToml = Join-Path $root "Cargo.toml"
$versionLine = Select-String -Path $cargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine) { throw "No se pudo leer la version de Cargo.toml" }
$version = $versionLine.Matches[0].Groups[1].Value
$name = "EmbroideryCraft-$version-win64"
$dest = if ([System.IO.Path]::IsPathRooted($OutDir)) {
    Join-Path $OutDir $name
} else {
    Join-Path $root (Join-Path $OutDir $name)
}

if (-not $NoBuild) {
    Write-Host "Compilando release..."
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release fallo" }
}

$exe = Join-Path $root "target\release\embroiderycraft.exe"
if (-not (Test-Path $exe)) {
    throw "No existe $exe. Ejecuta sin -NoBuild para compilarlo."
}

if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force -Path $dest | Out-Null

Copy-Item $exe (Join-Path $dest "EmbroideryCraft.exe")
foreach ($f in @("LICENSE", "README.md", "README.es.md", "THIRD-PARTY-LICENSES.md", "THIRD-PARTY-LICENSES.yaml")) {
    $src = Join-Path $root $f
    if (Test-Path $src) { Copy-Item $src $dest }
}
$docs = Join-Path $root "docs"
if (Test-Path $docs) {
    # El manual viaja tambien en PDF: se regenera si el Markdown o las
    # capturas son mas nuevos que el PDF ya generado.
    $manualPdf = Join-Path $PSScriptRoot "manual-pdf.ps1"
    if (Test-Path $manualPdf) {
        try {
            & $manualPdf
        } catch {
            Write-Warning "No se pudo regenerar el PDF del manual: $_"
        }
    }
    Copy-Item $docs (Join-Path $dest "docs") -Recurse
}

# Instalador y desinstalador graficos: quedan junto al ejecutable para que la
# carpeta extraida se instale con un doble clic, sin PowerShell.
$instalador = Join-Path $root "target\release\instalador.exe"
$desinstalador = Join-Path $root "target\release\desinstalador.exe"
foreach ($par in @(
    @($instalador, "Instalar EmbroideryCraft.exe"),
    @($desinstalador, "Desinstalar EmbroideryCraft.exe")
)) {
    if (-not (Test-Path $par[0])) {
        throw "No existe $($par[0]). Ejecuta sin -NoBuild para compilar el instalador."
    }
    Copy-Item $par[0] (Join-Path $dest $par[1])
}

# Respaldo legible de la version, por si fallan los metadatos del .exe.
$versionFile = Join-Path $dest "version.txt"
[System.IO.File]::WriteAllText(
    $versionFile,
    "$version`n",
    (New-Object System.Text.UTF8Encoding($false))
)

# DLLs del runtime de MinGW que el ejecutable puede necesitar.
$mingwbin = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin"
$runtime = @("libgcc_s_seh-1.dll", "libstdc++-6.dll", "libwinpthread-1.dll")
foreach ($dll in $runtime) {
    foreach ($dir in @((Join-Path $root "target\release"), $mingwbin)) {
        $src = Join-Path $dir $dll
        if (Test-Path $src) {
            Copy-Item $src $dest
            break
        }
    }
}

# Con la cadena MSVC el ejecutable depende del runtime de Visual C++: si el
# binario lo importa, se copian las DLLs redistribuibles junto al .exe para que
# el paquete funcione en un Windows sin el redistribuible instalado.
$needsMsvc = $false
$bytes = [System.IO.File]::ReadAllBytes($exe)
$ascii = [System.Text.Encoding]::ASCII.GetString($bytes)
if ($ascii.Contains("VCRUNTIME140.dll") -or $ascii.Contains("vcruntime140.dll")) {
    $needsMsvc = $true
}
if ($needsMsvc) {
    foreach ($dll in @("msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll")) {
        $src = Join-Path $env:SystemRoot (Join-Path "System32" $dll)
        if (Test-Path $src) { Copy-Item $src $dest }
    }
}

# Mesa/llvmpipe solo si se pide: son DLLs grandes utiles en VMs sin GPU.
if ($WithMesa) {
    $mesa = @(
        "opengl32.dll", "libEGL.dll", "libGLESv2.dll", "libGLESv1_CM.dll",
        "libgallium_wgl.dll", "libdlclose-skip.dll", "vulkan_lvp.dll",
        "vulkan_dzn.dll", "d3d10warp.dll", "dxil.dll", "libspirv_to_dxil.dll",
        "libVkLayer_MESA_overlay.dll"
    )
    foreach ($dll in $mesa) {
        $src = Join-Path $root (Join-Path "target\release" $dll)
        if (Test-Path $src) { Copy-Item $src $dest }
    }
}

$zip = "$dest.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $dest -DestinationPath $zip -CompressionLevel Optimal

$size = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host ""
Write-Host "Paquete creado: $zip ($size MB)"
Write-Host "Contenido:"
Get-ChildItem $dest | ForEach-Object { Write-Host ("  " + $_.Name) }
