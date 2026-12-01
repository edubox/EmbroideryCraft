// SPDX-License-Identifier: GPL-3.0-or-later
//! Lógica compartida por el instalador y el desinstalador de Windows.
//!
//! Todo se hace por usuario: los archivos van a una carpeta propia, los
//! accesos directos al perfil y la entrada de «Aplicaciones instaladas» a
//! `HKCU`. No hace falta administrador y no se toca nada del sistema.

use crate::i18n::{t, tf};
use semver::Version;
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_EXE: &str = "EmbroideryCraft.exe";
pub const INSTALLER_EXE: &str = "Instalar EmbroideryCraft.exe";
pub const UNINSTALLER_EXE: &str = "Desinstalar EmbroideryCraft.exe";
pub const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\EmbroideryCraft";

/// Qué hacer al comparar la versión instalada con la del paquete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Update,
    Reinstall,
    NewerInstalled,
}

pub fn action(installed: Option<&Version>, package: &Version) -> Action {
    match installed {
        None => Action::Install,
        Some(v) if v < package => Action::Update,
        Some(v) if v == package => Action::Reinstall,
        Some(_) => Action::NewerInstalled,
    }
}

/// Normaliza una carpeta para mostrarla y guardarla (sin barras invertidas
/// duplicadas ni barras normales).
pub fn clean_dir(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().replace('/', "\\"))
}

fn is_root_key(key: &str) -> bool {
    key.len() == 3 && key.as_bytes()[1] == b':' && key.ends_with('\\')
}

/// Clave de comparación de rutas de Windows (sin distinguir mayúsculas).
pub fn path_key(path: &Path) -> String {
    let mut key = path.to_string_lossy().replace('/', "\\").to_lowercase();
    if !is_root_key(&key) {
        while key.ends_with('\\') && key.len() > 1 {
            key.pop();
        }
    }
    key
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

/// ¿`child` está dentro de `parent` (o es la misma carpeta)?
pub fn path_inside(child: &Path, parent: &Path) -> bool {
    let child = path_key(child);
    let parent = path_key(parent);
    if child == parent {
        return true;
    }
    if parent.ends_with('\\') {
        child.starts_with(&parent)
    } else {
        child.starts_with(&format!("{parent}\\"))
    }
}

/// Devuelve un mensaje si la carpeta de destino no es válida.
pub fn destination_problem(source: &Path, destination: &Path) -> Option<&'static str> {
    if destination.as_os_str().is_empty() || destination.parent().is_none() {
        return Some(t("Elige una carpeta concreta, no la raíz de una unidad."));
    }
    if same_path(source, destination) {
        return Some(
            t("La carpeta de instalación no puede ser la misma que la carpeta del instalador."),
        );
    }
    if path_inside(destination, source) {
        return Some(t("Elige una carpeta fuera de la carpeta del instalador."));
    }
    if path_inside(source, destination) {
        return Some(
            t("La carpeta del instalador está dentro de la carpeta de instalación. Ejecútalo desde la carpeta descargada."),
        );
    }
    None
}

pub fn default_install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|p| PathBuf::from(p).join("AppData").join("Local"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Programs").join("EmbroideryCraft")
}

pub fn start_menu_shortcut() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|p| PathBuf::from(p).join("AppData").join("Roaming"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("EmbroideryCraft.lnk")
}

pub fn desktop_dir() -> Option<PathBuf> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Desktop, KF_FLAG_DEFAULT};

    let path = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, HANDLE::default())
    };
    if let Ok(path) = path {
        let text = unsafe { path.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(path.0 as *const _)) };
        if let Some(text) = text {
            return Some(PathBuf::from(text));
        }
    }

    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Desktop"))
        .filter(|p| p.is_dir())
}

pub fn desktop_shortcut() -> Option<PathBuf> {
    desktop_dir().map(|d| d.join("EmbroideryCraft.lnk"))
}

fn version_from_text(text: &str) -> Option<Version> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let text = text.strip_prefix('v').unwrap_or(text);
    Version::parse(text).ok()
}

pub fn version_file(dir: &Path) -> Option<Version> {
    fs::read_to_string(dir.join("version.txt"))
        .ok()
        .and_then(|text| version_from_text(&text))
}

/// Lee la versión de los metadatos del `.exe` (FILEVERSION).
pub fn file_version(path: &Path) -> Option<Version> {
    use std::ffi::c_void;
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };

    unsafe {
        let name = HSTRING::from(path.as_os_str());
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(&name, Some(&mut handle));
        if size == 0 {
            return None;
        }
        // Se reserva en u32 para que el bloque quede alineado a 4 bytes.
        let mut buffer = vec![0u32; (size as usize).div_ceil(4)];
        let data = buffer.as_mut_ptr() as *mut c_void;
        if GetFileVersionInfoW(&name, handle, size, data).is_err() {
            return None;
        }

        let sub = HSTRING::from("\\");
        let mut pointer = std::ptr::null_mut();
        let mut length = 0u32;
        let ok = VerQueryValueW(data.cast(), &sub, &mut pointer, &mut length);
        if !ok.as_bool() || pointer.is_null() {
            return None;
        }
        let info = std::ptr::read_unaligned(pointer as *const VS_FIXEDFILEINFO);
        if info.dwSignature != 0xFEEF04BD {
            return None;
        }
        let major = (info.dwFileVersionMS >> 16) as u64;
        let minor = (info.dwFileVersionMS & 0xffff) as u64;
        let patch = (info.dwFileVersionLS >> 16) as u64;
        Some(Version::new(major, minor, patch))
    }
}

pub fn package_version(source: &Path) -> Option<Version> {
    file_version(&source.join(APP_EXE)).or_else(|| version_file(source))
}

pub fn registered_install_dir() -> Option<PathBuf> {
    registry::read_string(UNINSTALL_KEY, "InstallLocation")
        .filter(|text| !text.trim().is_empty())
        .map(PathBuf::from)
}

pub fn installed_version(dir: &Path) -> Option<Version> {
    if let Some(registered) = registered_install_dir() {
        if same_path(&registered, dir) {
            if let Some(version) = registry::read_string(UNINSTALL_KEY, "DisplayVersion")
                .and_then(|text| version_from_text(&text))
            {
                return Some(version);
            }
        }
    }
    file_version(&dir.join(APP_EXE)).or_else(|| version_file(dir))
}

/// Un `.exe` en ejecución no se puede abrir para escritura en Windows.
pub fn is_locked(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    match fs::OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => {
            drop(file);
            false
        }
        Err(_) => true,
    }
}

pub fn launch_app(dir: &Path) -> Result<(), String> {
    std::process::Command::new(dir.join(APP_EXE))
        .current_dir(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| tf("No se pudo abrir EmbroideryCraft: {}", &[&format!("{e}")]))
}

pub struct InstallRequest {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub version: Version,
    pub desktop_shortcut: bool,
}

pub struct InstallReport {
    pub warnings: Vec<String>,
}

pub fn install(
    request: &InstallRequest,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<InstallReport, String> {
    let source = clean_dir(&request.source);
    let destination = clean_dir(&request.destination);
    if let Some(problem) = destination_problem(&source, &destination) {
        return Err(problem.to_string());
    }

    for file in [APP_EXE, UNINSTALLER_EXE] {
        if !source.join(file).is_file() {
            return Err(tf(
                "Falta {} en la carpeta del instalador:\n{}",
                &[&format!("{file}"), &source.display().to_string()],
            ));
        }
    }

    if is_locked(&destination.join(APP_EXE)) {
        return Err(t("Cierra EmbroideryCraft antes de instalar o actualizar.").to_string());
    }

    let parent = destination
        .parent()
        .ok_or_else(|| t("La carpeta de instalación no tiene una carpeta padre.").to_string())?;
    fs::create_dir_all(parent).map_err(|e| {
        tf(
            "No se pudo crear la carpeta de instalación {}:\n{}",
            &[&parent.display().to_string(), &format!("{e}")],
        )
    })?;

    let stage = sibling(&destination, "nuevo");
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(|e| {
            tf(
                "No se pudo limpiar una instalación anterior en {}:\n{}",
                &[&stage.display().to_string(), &format!("{e}")],
            )
        })?;
    }

    let result = (|| {
        progress(t("Copiando archivos..."), 0.05);
        copy_tree(&source, &stage, progress)?;

        progress(t("Instalando los archivos nuevos..."), 0.78);
        let backup = replace_dir(&stage, &destination)?;
        let mut warnings = Vec::new();
        if let Some(backup) = backup {
            warnings.push(tf(
                "No se pudo borrar la copia anterior ({}). Puedes eliminarla a mano.",
                &[&backup.display().to_string()],
            ));
        }

        progress(t("Creando accesos directos..."), 0.87);
        if let Err(error) = create_shortcut(
            &start_menu_shortcut(),
            &destination.join(APP_EXE),
            &destination,
        ) {
            warnings.push(error);
        }
        if request.desktop_shortcut {
            if let Some(shortcut) = desktop_shortcut() {
                if let Err(error) =
                    create_shortcut(&shortcut, &destination.join(APP_EXE), &destination)
                {
                    warnings.push(error);
                }
            }
        }

        progress(t("Registrando la desinstalación..."), 0.94);
        registry::write_install(
            &request.version,
            &destination,
            estimated_size_kb(&destination),
        )?;

        progress(t("Listo"), 1.0);
        Ok(InstallReport { warnings })
    })();

    if stage.exists() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

fn sibling(destination: &Path, tag: &str) -> PathBuf {
    let name = destination
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "EmbroideryCraft".to_string());
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    destination.with_file_name(format!("{name}.{tag}-{}-{stamp}", std::process::id()))
}

fn collect_files(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let dir = root.join(relative);
    let entries = fs::read_dir(&dir)
        .map_err(|e| tf("No se pudo leer {}:\n{}", &[&dir.display().to_string(), &format!("{e}")]))?;
    for entry in entries {
        let entry = entry.map_err(|e| tf("No se pudo leer {}:\n{}", &[&dir.display().to_string(), &format!("{e}")]))?;
        let file_type = entry
            .file_type()
            .map_err(|e| tf("No se pudo leer {}:\n{}", &[&entry.path().display().to_string(), &format!("{e}")]))?;
        let child = relative.join(entry.file_name());
        if file_type.is_dir() {
            collect_files(root, &child, files)?;
        } else if file_type.is_file() {
            files.push(child);
        }
    }
    Ok(())
}

pub fn copy_tree(
    source: &Path,
    destination: &Path,
    progress: &mut dyn FnMut(&str, f32),
) -> Result<usize, String> {
    let mut files = Vec::new();
    collect_files(source, Path::new(""), &mut files)?;
    files.sort();
    if files.is_empty() {
        return Err(t("La carpeta del instalador está vacía.").to_string());
    }

    fs::create_dir_all(destination).map_err(|e| {
        tf(
            "No se pudo crear la carpeta temporal {}:\n{}",
            &[&destination.display().to_string(), &format!("{e}")],
        )
    })?;

    let total = files.len();
    for (index, relative) in files.iter().enumerate() {
        let from = source.join(relative);
        let to = destination.join(relative);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| tf("No se pudo crear {}:\n{}", &[&parent.display().to_string(), &format!("{e}")]))?;
        }
        fs::copy(&from, &to).map_err(|e| {
            tf(
                "No se pudo copiar {} a {}:\n{}",
                &[&from.display().to_string(), &to.display().to_string(), &format!("{e}")],
            )
        })?;
        let done = (index + 1) as f32 / total as f32;
        progress(
            &tf("Copiando archivos... ({}/{})", &[&format!("{}", index + 1), &format!("{total}")]),
            0.05 + 0.70 * done,
        );
    }
    Ok(total)
}

/// Cambia la carpeta de instalación por la copia nueva. Si algo falla al
/// renombrar, intenta restaurar la instalación anterior.
fn replace_dir(stage: &Path, destination: &Path) -> Result<Option<PathBuf>, String> {
    if !stage.is_dir() {
        return Err(t("No se creó la copia temporal de la instalación.").to_string());
    }
    if destination.exists() && !destination.is_dir() {
        return Err(tf(
            "La ruta de instalación existe y no es una carpeta:\n{}",
            &[&destination.display().to_string()],
        ));
    }

    if !destination.exists() {
        fs::rename(stage, destination).map_err(|e| {
            tf(
                "No se pudo mover la instalación a {}:\n{}",
                &[&destination.display().to_string(), &format!("{e}")],
            )
        })?;
        return Ok(None);
    }

    let backup = sibling(destination, "anterior");
    fs::rename(destination, &backup).map_err(|e| {
        tf(
            "No se pudo preparar la actualización de {}:\n{}\n\nCierra EmbroideryCraft y vuelve a intentarlo.",
            &[&destination.display().to_string(), &format!("{e}")],
        )
    })?;

    match fs::rename(stage, destination) {
        Ok(()) => {
            if fs::remove_dir_all(&backup).is_err() {
                Ok(Some(backup))
            } else {
                Ok(None)
            }
        }
        Err(error) => {
            let _ = fs::rename(&backup, destination);
            Err(tf(
                "No se pudo activar la instalación nueva:\n{}\n\nSe restauró la versión anterior.",
                &[&format!("{error}")],
            ))
        }
    }
}

pub fn estimated_size_kb(dir: &Path) -> u32 {
    fn walk(dir: &Path, total: &mut u64) {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_dir() {
                        walk(&entry.path(), total);
                    } else {
                        *total += metadata.len();
                    }
                }
            }
        }
    }
    let mut total = 0u64;
    walk(dir, &mut total);
    (total / 1024).min(u32::MAX as u64) as u32
}

fn com_init() -> Result<bool, String> {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if result.is_ok() {
        Ok(true)
    } else if result == RPC_E_CHANGED_MODE {
        // Otro componente de este hilo ya inicializó COM con otro modelo;
        // los objetos de shell siguen funcionando.
        Ok(false)
    } else {
        Err(tf("No se pudo inicializar COM ({})", &[&format!("{result}")]))
    }
}

pub fn create_shortcut(
    shortcut: &Path,
    executable: &Path,
    working_dir: &Path,
) -> Result<(), String> {
    use windows::core::{HSTRING, Interface};
    use windows::Win32::Foundation::TRUE;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    if let Some(parent) = shortcut.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            tf(
                "No se pudo crear la carpeta del acceso directo {}:\n{}",
                &[&parent.display().to_string(), &format!("{e}")],
            )
        })?;
    }

    let initialized = com_init()?;
    let result = (|| -> windows::core::Result<()> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(executable.as_os_str()))?;
            link.SetWorkingDirectory(&HSTRING::from(working_dir.as_os_str()))?;
            link.SetIconLocation(&HSTRING::from(executable.as_os_str()), 0)?;
            link.SetDescription(&HSTRING::from("EmbroideryCraft"))?;
            let file: IPersistFile = link.cast()?;
            file.Save(&HSTRING::from(shortcut.as_os_str()), TRUE)?;
        }
        Ok(())
    })();
    if initialized {
        unsafe { CoUninitialize() };
    }
    result.map_err(|e| {
        tf(
            "No se pudo crear el acceso directo {}:\n{}",
            &[&shortcut.display().to_string(), &format!("{e}")],
        )
    })
}

pub fn shortcut_target(shortcut: &Path) -> Result<PathBuf, String> {
    use windows::core::{HSTRING, Interface};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let initialized = com_init()?;
    let result = (|| -> windows::core::Result<PathBuf> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(&HSTRING::from(shortcut.as_os_str()), STGM_READ)?;
            let mut buffer = vec![0u16; 32768];
            link.GetPath(&mut buffer, std::ptr::null_mut(), 0)?;
            let length = buffer
                .iter()
                .position(|&value| value == 0)
                .unwrap_or(buffer.len());
            Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
        }
    })();
    if initialized {
        unsafe { CoUninitialize() };
    }
    result.map_err(|e| {
        tf(
            "No se pudo leer el acceso directo {}:\n{}",
            &[&shortcut.display().to_string(), &format!("{e}")],
        )
    })
}

pub fn remove_shortcut_for(shortcut: &Path, install_dir: &Path) -> Result<bool, String> {
    if !shortcut.exists() {
        return Ok(false);
    }
    let target = shortcut_target(shortcut)?;
    if path_inside(&target, install_dir) {
        fs::remove_file(shortcut)
            .map_err(|e| tf("No se pudo borrar {}:\n{}", &[&shortcut.display().to_string(), &format!("{e}")]))?;
        Ok(true)
    } else {
        Ok(false)
    }
}

pub struct UninstallInfo {
    pub version: Option<Version>,
    pub directory: PathBuf,
}

pub fn uninstall_info(exe_dir: &Path) -> Result<UninstallInfo, String> {
    let directory = clean_dir(exe_dir);
    if directory.as_os_str().is_empty() {
        return Err(t("No se pudo localizar la carpeta de instalación.").to_string());
    }

    let registered = registry::read_string(UNINSTALL_KEY, "InstallLocation").ok_or_else(|| {
        t("No hay ninguna instalación de EmbroideryCraft registrada en este usuario.").to_string()
    })?;
    if !same_path(Path::new(&registered), &directory) {
        return Err(tf(
            "Esta carpeta no coincide con la instalación registrada:\n{}\n\nAbre «Aplicaciones instaladas» y desinstala EmbroideryCraft desde allí.",
            &[&registered],
        ));
    }

    if is_locked(&directory.join(APP_EXE)) {
        return Err(t("Cierra EmbroideryCraft antes de desinstalarlo.").to_string());
    }

    Ok(UninstallInfo {
        version: installed_version(&directory),
        directory,
    })
}

pub fn remove_installation(info: &UninstallInfo) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    for shortcut in [Some(start_menu_shortcut()), desktop_shortcut()]
        .into_iter()
        .flatten()
    {
        match remove_shortcut_for(&shortcut, &info.directory) {
            Ok(_) => {}
            Err(error) => warnings.push(error),
        }
    }

    registry::remove_install(&info.directory)?;
    Ok(warnings)
}

fn batch_escape(text: &str) -> String {
    text.replace('%', "%%")
}

pub fn schedule_delete(directory: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let batch = std::env::temp_dir().join(format!(
        "embroiderycraft-desinstalar-{}.cmd",
        std::process::id()
    ));
    let directory = batch_escape(&directory.display().to_string());
    let script = format!(
        "@echo off\r\nping -n 3 127.0.0.1 >nul\r\nrmdir /s /q \"{directory}\"\r\ndel \"%~f0\"\r\n"
    );
    fs::write(&batch, script)
        .map_err(|e| tf("No se pudo preparar el borrado de la carpeta:\n{}", &[&format!("{e}")]))?;

    // CREATE_NO_WINDOW: el usuario no debe ver ninguna consola.
    std::process::Command::new("cmd")
        .arg("/C")
        .arg(&batch)
        .creation_flags(0x0800_0000)
        .spawn()
        .map(|_| ())
        .map_err(|e| tf("No se pudo iniciar el borrado de la carpeta:\n{}", &[&format!("{e}")]))
}

pub mod message {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDYES, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MB_ICONERROR,
        MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO,
    };

    fn show(text: &str, caption: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        unsafe {
            MessageBoxW(
                HWND::default(),
                &HSTRING::from(text),
                &HSTRING::from(caption),
                style,
            )
        }
    }

    pub fn info(text: &str, caption: &str) {
        let _ = show(
            text,
            caption,
            MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONINFORMATION.0),
        );
    }

    pub fn error(text: &str, caption: &str) {
        let _ = show(text, caption, MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONERROR.0));
    }

    pub fn confirm(text: &str, caption: &str) -> bool {
        let result = show(
            text,
            caption,
            MESSAGEBOX_STYLE(MB_YESNO.0 | MB_ICONQUESTION.0),
        );
        result.0 == IDYES.0
    }
}

pub mod registry {
    use super::*;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_EXPAND_SZ,
        REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
    };

    fn wide_bytes(text: &str) -> Vec<u8> {
        let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        unsafe {
            std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2).to_vec()
        }
    }

    fn decode_wide(bytes: &[u8]) -> Option<String> {
        if bytes.len() % 2 != 0 {
            return None;
        }
        let wide: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&value| value != 0)
            .collect();
        Some(String::from_utf16_lossy(&wide))
    }

    pub fn read_string(subkey: &str, name: &str) -> Option<String> {
        unsafe {
            let mut key = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(subkey),
                0,
                KEY_READ,
                &mut key,
            ) != ERROR_SUCCESS
            {
                return None;
            }

            let value = HSTRING::from(name);
            let mut kind = REG_VALUE_TYPE::default();
            let mut size = 0u32;
            let status = RegQueryValueExW(
                key,
                &value,
                None,
                Some(&mut kind),
                None,
                Some(&mut size),
            );
            if status != ERROR_SUCCESS || size == 0 {
                let _ = RegCloseKey(key);
                return None;
            }

            let mut data = vec![0u8; size as usize];
            let status = RegQueryValueExW(
                key,
                &value,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut size),
            );
            let _ = RegCloseKey(key);
            if status != ERROR_SUCCESS {
                return None;
            }
            if kind != REG_SZ && kind != REG_EXPAND_SZ {
                return None;
            }
            decode_wide(&data[..size as usize])
        }
    }

    fn set_value(key: HKEY, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<(), String> {
        let status = unsafe {
            RegSetValueExW(
                key,
                &HSTRING::from(name),
                0,
                kind,
                Some(data),
            )
        };
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(tf(
                "No se pudo escribir el valor «{}» en el registro ({})",
                &[&name, &format!("{}", status.0)],
            ))
        }
    }

    fn set_string(key: HKEY, name: &str, value: &str) -> Result<(), String> {
        set_value(key, name, REG_SZ, &wide_bytes(value))
    }

    fn set_dword(key: HKEY, name: &str, value: u32) -> Result<(), String> {
        set_value(key, name, REG_DWORD, &value.to_le_bytes())
    }

    pub fn write_install(version: &Version, directory: &Path, size_kb: u32) -> Result<(), String> {
        unsafe {
            let mut key = HKEY::default();
            let status = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(UNINSTALL_KEY),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            );
            if status != ERROR_SUCCESS {
                return Err(tf(
                    "No se pudo crear la entrada de desinstalación en el registro ({})",
                    &[&format!("{}", status.0)],
                ));
            }

            let exe = directory.join(APP_EXE);
            let uninstaller = directory.join(UNINSTALLER_EXE);
            let result = (|| {
                set_string(key, "DisplayName", "EmbroideryCraft")?;
                set_string(key, "DisplayVersion", &version.to_string())?;
                set_string(key, "Publisher", "edubox")?;
                set_string(key, "InstallLocation", &directory.display().to_string())?;
                set_string(
                    key,
                    "DisplayIcon",
                    &format!("{},0", exe.display()),
                )?;
                set_string(
                    key,
                    "UninstallString",
                    &format!("\"{}\"", uninstaller.display()),
                )?;
                set_dword(key, "NoModify", 1)?;
                set_dword(key, "NoRepair", 1)?;
                set_dword(key, "EstimatedSize", size_kb)?;
                Ok(())
            })();
            let _ = RegCloseKey(key);
            result
        }
    }

    pub fn remove_install(directory: &Path) -> Result<(), String> {
        let registered = match read_string(UNINSTALL_KEY, "InstallLocation") {
            Some(value) => value,
            None => return Ok(()),
        };
        if !same_path(Path::new(&registered), directory) {
            return Err(tf(
                "La entrada del registro apunta a otra carpeta:\n{}",
                &[&registered],
            ));
        }

        let status = unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL_KEY))
        };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(tf(
                "No se pudo borrar la entrada de desinstalación del registro ({})",
                &[&format!("{}", status.0)],
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones_para_elegir_accion() {
        let package = Version::parse("0.6.3").unwrap();
        assert_eq!(action(None, &package), Action::Install);
        assert_eq!(
            action(Some(&Version::parse("0.6.2").unwrap()), &package),
            Action::Update
        );
        assert_eq!(
            action(Some(&Version::parse("0.6.3").unwrap()), &package),
            Action::Reinstall
        );
        assert_eq!(
            action(Some(&Version::parse("0.7.0").unwrap()), &package),
            Action::NewerInstalled
        );
    }

    #[test]
    fn normaliza_y_compara_rutas() {
        assert!(same_path(
            Path::new(r"C:\Users\Ana\EmbroideryCraft\"),
            Path::new(r"c:/users/ana/embroiderycraft")
        ));
        assert!(path_inside(
            Path::new(r"C:\Users\Ana\EmbroideryCraft\EmbroideryCraft.exe"),
            Path::new(r"C:\Users\Ana\EmbroideryCraft")
        ));
        assert!(!path_inside(
            Path::new(r"C:\Users\Ana\EmbroideryCraft2\EmbroideryCraft.exe"),
            Path::new(r"C:\Users\Ana\EmbroideryCraft")
        ));
        assert!(path_inside(
            Path::new(r"C:\Users\Ana\EmbroideryCraft"),
            Path::new(r"C:\")
        ));
    }

    #[test]
    fn rechaza_destinos_peligrosos() {
        let source = Path::new(r"C:\Descargas\EmbroideryCraft-0.6.3");
        assert!(destination_problem(source, source).is_some());
        assert!(destination_problem(source, Path::new(r"C:\Descargas\EmbroideryCraft-0.6.3\sub")).is_some());
        assert!(destination_problem(source, Path::new(r"C:\Descargas")).is_some());
        assert!(destination_problem(source, Path::new(r"C:\")).is_some());
        assert!(destination_problem(source, Path::new(r"C:\Programs\EmbroideryCraft")).is_none());
    }

    #[test]
    fn escribe_y_borra_arboles_de_prueba() {
        let root = std::env::temp_dir().join(format!(
            "embroiderycraft-prueba-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("origen");
        let copied = root.join("copia");
        fs::create_dir_all(source.join("docs")).unwrap();
        fs::write(source.join("a.txt"), b"uno").unwrap();
        fs::write(source.join("docs").join("b.txt"), b"dos").unwrap();

        let mut progress = |_: &str, _: f32| {};
        let count = copy_tree(&source, &copied, &mut progress).unwrap();
        assert_eq!(count, 2);
        assert_eq!(fs::read(copied.join("docs").join("b.txt")).unwrap(), b"dos");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sustituye_una_instalacion_existente_sin_dejar_restos() {
        let root = std::env::temp_dir().join(format!(
            "embroiderycraft-swap-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let destination = root.join("EmbroideryCraft");
        let stage = root.join("EmbroideryCraft.nuevo");
        fs::create_dir_all(&destination).unwrap();
        fs::create_dir_all(&stage).unwrap();
        fs::write(destination.join("viejo.txt"), b"viejo").unwrap();
        fs::write(stage.join("nuevo.txt"), b"nuevo").unwrap();

        let backup = replace_dir(&stage, &destination).unwrap();
        assert!(backup.is_none());
        assert!(!destination.join("viejo.txt").exists());
        assert_eq!(fs::read(destination.join("nuevo.txt")).unwrap(), b"nuevo");
        assert!(!stage.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn escapa_porcentajes_para_el_batch() {
        assert_eq!(batch_escape(r"C:\100%\EmbroideryCraft"), r"C:\100%%\EmbroideryCraft");
    }

    #[test]
    fn lee_version_desde_archivo() {
        let dir = std::env::temp_dir().join(format!(
            "embroiderycraft-version-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("version.txt"), "\u{feff}v0.6.3\n").unwrap();
        assert_eq!(
            version_file(&dir),
            Some(Version::parse("0.6.3").unwrap())
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
