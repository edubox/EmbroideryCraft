# SPDX-License-Identifier: GPL-3.0-or-later
# Instalador por usuario de EmbroideryCraft para Windows x64.
#
# Funciona en dos modos:
#   * desde el repositorio (scripts\instalar.ps1): toma el ZIP de dist\ o el
#     que indiques con -Zip;
#   * desde una copia portable ya extraida (instalar.ps1 junto al exe): instala
#     esa misma carpeta.
#
# Copia los archivos a %LOCALAPPDATA%\Programs\EmbroideryCraft, crea el acceso
# del menu Inicio y registra la entrada de «Aplicaciones y caracteristicas».
#
# Uso:
#   .\scripts\instalar.ps1
#   .\scripts\instalar.ps1 -DesktopShortcut
#   .\scripts\instalar.ps1 -InstallDir "D:\Juegos\EmbroideryCraft" -NoShortcut
#
# No requiere administrador y no toca archivos del sistema.

param(
    [string]$Zip,
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\EmbroideryCraft"),
    [switch]$DesktopShortcut,
    [switch]$NoShortcut,
    [switch]$NoRegistry
)

$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$portableExe = Join-Path $here "EmbroideryCraft.exe"
$portable = Test-Path $portableExe
$root = if ($portable) { $here } else { Split-Path -Parent $here }
Set-Location $root

$cargoToml = Join-Path $root "Cargo.toml"
if (Test-Path $cargoToml) {
    $versionLine = Select-String -Path $cargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $versionLine) { throw "No se pudo leer la version de Cargo.toml" }
    $version = $versionLine.Matches[0].Groups[1].Value
} elseif ($portable) {
    $info = (Get-Item $portableExe).VersionInfo
    $version = if ($info.FileVersion) { $info.FileVersion.Trim() } else { "0.0.0" }
} else {
    throw "No se encontro Cargo.toml ni EmbroideryCraft.exe junto al instalador."
}

if (Get-Process embroiderycraft -ErrorAction SilentlyContinue) {
    throw "Cierra EmbroideryCraft antes de instalar o actualizar."
}

$stage = $null
if ($portable) {
    $src = $here
    if (-not (Test-Path $portableExe)) {
        throw "No se encontro EmbroideryCraft.exe junto al instalador."
    }
    $destFull = [System.IO.Path]::GetFullPath($InstallDir).TrimEnd('\')
    $srcFull = [System.IO.Path]::GetFullPath($src).TrimEnd('\')
    if ($destFull -ieq $srcFull) {
        throw "La carpeta de instalacion no puede ser la misma que la portable."
    }
} else {
    if (-not $Zip) {
        $Zip = Join-Path $root (Join-Path "dist" "EmbroideryCraft-$version-win64.zip")
    }
    if (-not (Test-Path $Zip)) {
        throw "No existe $Zip. Ejecuta primero .\scripts\empaquetar.ps1"
    }
    $stage = Join-Path $env:TEMP ("ec-install-" + [guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    Expand-Archive -Path $Zip -DestinationPath $stage -Force
    $candidate = Get-ChildItem $stage -Directory | Select-Object -First 1
    $src = if ($candidate) { $candidate.FullName } else { $stage }
    if (-not (Test-Path (Join-Path $src "EmbroideryCraft.exe"))) {
        throw "El ZIP no contiene EmbroideryCraft.exe"
    }
}

try {
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Copy-Item (Join-Path $src "*") $InstallDir -Recurse -Force
} finally {
    if ($stage -and (Test-Path $stage)) {
        Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
    }
}

$exe = Join-Path $InstallDir "EmbroideryCraft.exe"

$uninstaller = Join-Path $InstallDir "desinstalar.ps1"
if (-not (Test-Path $uninstaller)) {
    $candidates = @(
        (Join-Path $root "scripts\desinstalar.ps1"),
        (Join-Path $here "desinstalar.ps1")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { Copy-Item $c $uninstaller -Force; break }
    }
}

if (-not $NoShortcut) {
    $shell = New-Object -ComObject WScript.Shell
    $programs = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    New-Item -ItemType Directory -Force -Path $programs | Out-Null
    $lnk = Join-Path $programs "EmbroideryCraft.lnk"
    $s = $shell.CreateShortcut($lnk)
    $s.TargetPath = $exe
    $s.WorkingDirectory = $InstallDir
    $s.IconLocation = "$exe,0"
    $s.Description = "EmbroideryCraft"
    $s.Save()
    if ($DesktopShortcut) {
        $desktop = [Environment]::GetFolderPath("Desktop")
        $s2 = $shell.CreateShortcut((Join-Path $desktop "EmbroideryCraft.lnk"))
        $s2.TargetPath = $exe
        $s2.WorkingDirectory = $InstallDir
        $s2.IconLocation = "$exe,0"
        $s2.Description = "EmbroideryCraft"
        $s2.Save()
    }
}

if (-not $NoRegistry) {
    $key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\EmbroideryCraft"
    New-Item -Path $key -Force | Out-Null
    $uninstallCmd = if (Test-Path $uninstaller) {
        "powershell -ExecutionPolicy Bypass -File `"$uninstaller`""
    } else {
        "cmd /c rmdir /s /q `"$InstallDir`""
    }
    $props = @{
        DisplayName     = "EmbroideryCraft"
        DisplayVersion  = $version
        Publisher       = "edubox"
        InstallLocation = $InstallDir
        DisplayIcon     = $exe
        UninstallString = $uninstallCmd
        NoModify        = 1
        NoRepair        = 1
    }
    foreach ($k in $props.Keys) { Set-ItemProperty -Path $key -Name $k -Value $props[$k] }
}

Write-Host ""
Write-Host "EmbroideryCraft $version instalado en:"
Write-Host "  $InstallDir"
if (-not $NoShortcut) { Write-Host "  Acceso creado en el menu Inicio" }
if (-not $NoRegistry) { Write-Host "  Entrada de desinstalacion registrada (HKCU)" }
Write-Host ""
Write-Host "Para desinstalar: $InstallDir\desinstalar.ps1"
