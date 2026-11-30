# SPDX-License-Identifier: GPL-3.0-or-later
# Regenera los PDF del manual a partir de sus Markdown:
#   docs\manual\manual.md    -> docs\manual\manual.pdf     (español)
#   docs\manual\manual.en.md -> docs\manual\manual-en.pdf  (inglés)
#
# Uso:
#   .\scripts\manual-pdf.ps1              # solo lo que haya cambiado
#   .\scripts\manual-pdf.ps1 -Force       # siempre
#   .\scripts\manual-pdf.ps1 -Solo en     # un solo idioma (es | en)
#
# Necesita Node.js 22+ en el PATH y Microsoft Edge (o Chrome). El conversor
# scripts\manual-pdf.mjs no usa dependencias de npm.

param(
    [switch]$Force,
    [string]$Solo = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$img = Join-Path $root "docs\manual\img"
$conversor = Join-Path $PSScriptRoot "manual-pdf.mjs"

if ($Solo -and $Solo -notin @("es", "en")) {
    throw "Idioma no válido: '$Solo'. Usa es o en."
}

$manuales = @(
    @{
        Lang = "es"
        Md   = Join-Path $root "docs\manual\manual.md"
        Pdf  = Join-Path $root "docs\manual\manual.pdf"
    },
    @{
        Lang = "en"
        Md   = Join-Path $root "docs\manual\manual.en.md"
        Pdf  = Join-Path $root "docs\manual\manual-en.pdf"
    }
)
if ($Solo) { $manuales = @($manuales | Where-Object { $_.Lang -eq $Solo }) }

$node = $null
$pendientes = @()

foreach ($m in $manuales) {
    if (-not (Test-Path $m.Md)) {
        Write-Host "Sin Markdown, se omite: $($m.Md)"
        continue
    }

    # El PDF depende del Markdown, de las capturas y del propio conversor: se
    # regenera si cualquiera es mas nuevo que el PDF (o con -Force).
    $fuentes = @(Get-Item $m.Md, $conversor)
    if (Test-Path $img) {
        $fuentes += Get-ChildItem $img -Recurse -File -Include *.png
    }
    $masNuevo = ($fuentes | Measure-Object LastWriteTime -Maximum).Maximum

    if (-not $Force -and (Test-Path $m.Pdf) -and
        (Get-Item $m.Pdf).LastWriteTime -ge $masNuevo) {
        Write-Host "PDF al dia: $($m.Pdf)"
        continue
    }

    if (-not $node) {
        $node = Get-Command node -ErrorAction SilentlyContinue
        if (-not $node) {
            throw "Node.js no esta en el PATH; hace falta para generar los PDF del manual."
        }
    }

    & $node.Source $conversor --input $m.Md --output $m.Pdf --lang $m.Lang
    if ($LASTEXITCODE -ne 0) {
        throw "La conversion de $($m.Md) a PDF fallo (codigo $LASTEXITCODE)."
    }
    $pendientes += $m.Pdf
}

foreach ($pdf in $pendientes) {
    Write-Host "PDF actualizado: $pdf"
}
