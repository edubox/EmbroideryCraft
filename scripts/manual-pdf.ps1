# SPDX-License-Identifier: GPL-3.0-or-later
# Regenera docs\manual\manual.pdf a partir de docs\manual\manual.md.
#
# Uso:
#   .\scripts\manual-pdf.ps1           # solo si el manual o sus figuras cambiaron
#   .\scripts\manual-pdf.ps1 -Force    # siempre
#
# Necesita Node.js 22+ en el PATH y Microsoft Edge (o Chrome). El conversor
# scripts\manual-pdf.mjs no usa dependencias de npm.

param(
    [switch]$Force
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$md = Join-Path $root "docs\manual\manual.md"
$pdf = Join-Path $root "docs\manual\manual.pdf"
$img = Join-Path $root "docs\manual\img"

if (-not (Test-Path $md)) { throw "No existe $md" }

# El PDF depende del Markdown, de las capturas y del propio conversor: se
# regenera si cualquiera es mas nuevo que el PDF (o con -Force).
$fuentes = @(Get-Item $md, (Join-Path $PSScriptRoot "manual-pdf.mjs"))
if (Test-Path $img) {
    $fuentes += Get-ChildItem $img -Recurse -File -Include *.png
}
$masNuevo = ($fuentes | Measure-Object LastWriteTime -Maximum).Maximum

if (-not $Force -and (Test-Path $pdf) -and
    (Get-Item $pdf).LastWriteTime -ge $masNuevo) {
    Write-Host "Manual en PDF al dia: $pdf"
    exit 0
}

$node = Get-Command node -ErrorAction SilentlyContinue
if (-not $node) {
    throw "Node.js no esta en el PATH; hace falta para generar el PDF del manual."
}

& $node.Source (Join-Path $PSScriptRoot "manual-pdf.mjs")
if ($LASTEXITCODE -ne 0) {
    throw "La conversion del manual a PDF fallo (codigo $LASTEXITCODE)."
}
Write-Host "PDF actualizado: $pdf"
