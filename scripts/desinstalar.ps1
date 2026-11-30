# SPDX-License-Identifier: GPL-3.0-or-later
# Desinstalador por usuario de EmbroideryCraft (lo copia el instalador).
#
# Quita el acceso del menú Inicio, la entrada de «Aplicaciones y
# características» y la carpeta de instalación. Solo borra lo que apunta a
# esta misma carpeta, así que es seguro ejecutarlo desde una copia portable.

$ErrorActionPreference = "SilentlyContinue"
$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$shell = New-Object -ComObject WScript.Shell

$shortcuts = @(
    (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\EmbroideryCraft.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "EmbroideryCraft.lnk")
)
foreach ($lnk in $shortcuts) {
    if (-not (Test-Path $lnk)) { continue }
    $target = $shell.CreateShortcut($lnk).TargetPath
    if ($target -and $target.StartsWith($dir, [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item $lnk -Force
    }
}

$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\EmbroideryCraft"
if (Test-Path $key) {
    $loc = (Get-ItemProperty -Path $key -Name InstallLocation).InstallLocation
    if ($loc -and $loc.TrimEnd('\') -eq $dir.TrimEnd('\')) {
        Remove-Item $key -Recurse -Force
    }
}

# cmd espera a que PowerShell cierre el .ps1 antes de borrar la carpeta.
$cmd = "ping -n 3 127.0.0.1 >nul & rmdir /s /q `"$dir`""
Start-Process -FilePath "cmd.exe" -ArgumentList "/c $cmd" -WindowStyle Hidden
Write-Host "EmbroideryCraft desinstalado. La carpeta se borrara en unos segundos."
