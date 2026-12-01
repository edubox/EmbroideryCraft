// SPDX-License-Identifier: GPL-3.0-or-later
//! Instalador gráfico de EmbroideryCraft para Windows.
//!
//! Se ejecuta desde la carpeta extraída del ZIP, junto a
//! `EmbroideryCraft.exe`. Instala o actualiza la copia del usuario, crea los
//! accesos directos y registra el desinstalador. La versión disponible se lee
//! de los metadatos del propio `EmbroideryCraft.exe`; no necesita red.
//!
//! La ventana se dibuja con la API nativa de Windows (GDI y controles
//! estándar). Así funciona también en equipos sin OpenGL 3 ni Vulkan, donde un
//! lienzo acelerado por GPU se queda en negro o ni siquiera arranca.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../i18n.rs"]
#[allow(dead_code)]
mod i18n;

#[cfg(windows)]
#[allow(dead_code)]
#[path = "comun/mod.rs"]
mod comun;

#[cfg(not(windows))]
fn main() {
    eprintln!("{}", i18n::t("El instalador gráfico solo está disponible en Windows."));
}

#[cfg(windows)]
fn main() {
    i18n::init();
    unsafe {
        imp::run();
    }
}

#[cfg(windows)]
mod imp {
    use super::comun;
    use super::i18n::{t, tf};
    use semver::Version;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
        InvalidateRect, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET, HBRUSH, HDC,
        HFONT, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
        GetMessageW, HMENU, LoadCursorW, PostMessageW, RegisterClassW, SendMessageW,
        SetWindowTextW, ShowWindow, TranslateMessage, IDC_ARROW, MSG, SW_SHOW, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY, WM_PAINT,
        WM_SETFONT, WNDCLASSW,
    };

    const CREAM_RGB: (u8, u8, u8) = (0xFF, 0xF3, 0xE3);
    const NAVY_RGB: (u8, u8, u8) = (0x23, 0x2E, 0x57);
    const RED_RGB: (u8, u8, u8) = (0xF0, 0x54, 0x4F);
    const WHITE: COLORREF = COLORREF(0x00FF_FFFF);
    const CREAM: COLORREF = colorref(CREAM_RGB);
    const NAVY: COLORREF = colorref(NAVY_RGB);

    const ID_INSTALL: usize = 1001;
    const ID_CANCEL: usize = 1002;
    const ID_BROWSE: usize = 1003;
    const ID_SHORTCUT: usize = 1004;

    const WM_PROGRESS: u32 = WM_APP + 1;
    const WM_DONE: u32 = WM_APP + 2;

    const BM_SETCHECK: u32 = 0x00F1;
    const BM_GETCHECK: u32 = 0x00F0;
    const BST_CHECKED: isize = 1;
    const SS_LEFT: WINDOW_STYLE = WINDOW_STYLE(0);
    const SS_RIGHT: WINDOW_STYLE = WINDOW_STYLE(2);
    const BS_PUSHBUTTON: WINDOW_STYLE = WINDOW_STYLE(0);
    const BS_DEFPUSHBUTTON: WINDOW_STYLE = WINDOW_STYLE(1);
    const BS_AUTOCHECKBOX: WINDOW_STYLE = WINDOW_STYLE(3);
    const WS_CHILD_VIS: WINDOW_STYLE = WINDOW_STYLE(0x4000_0000 | 0x1000_0000);

    const fn colorref((r, g, b): (u8, u8, u8)) -> COLORREF {
        COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Phase {
        Ready,
        Working,
        Done,
        Failed,
    }

    struct Ui {
        hwnd: HWND,
        title: HWND,
        subtitle: HWND,
        version: HWND,
        heading: HWND,
        body: HWND,
        dest_label: HWND,
        dest: HWND,
        status: HWND,
        footer: HWND,
        install: HWND,
        cancel: HWND,
        browse: HWND,
        shortcut: HWND,
        source: PathBuf,
        destination: PathBuf,
        package: Option<Version>,
        installed: Option<Version>,
        phase: Phase,
        progress: f32,
        warnings: Vec<String>,
        error: Option<String>,
        init_error: Option<String>,
        cream_brush: HBRUSH,
        navy_brush: HBRUSH,
        fonts: Vec<HFONT>,
    }

    thread_local! {
        static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    }

    struct SendHwnd(HWND);
    unsafe impl Send for SendHwnd {}
    impl SendHwnd {
        fn raw(&self) -> HWND {
            self.0
        }
    }

    pub unsafe fn run() {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("EmbroideryCraftSetup");
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc = WNDCLASSW {
            style: windows::Win32::UI::WindowsAndMessaging::CS_HREDRAW
                | windows::Win32::UI::WindowsAndMessaging::CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance.into(),
            hIcon: Default::default(),
            hCursor: cursor,
            hbrBackground: CreateSolidBrush(CREAM),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: class,
        };
        RegisterClassW(&wc);

        let style = WINDOW_STYLE(
            0x00CF_0000, // WS_OVERLAPPEDWINDOW sin maximizar: título, borde, sistema
        ) & !WINDOW_STYLE(0x0001_0000); // quita WS_MAXIMIZEBOX
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(t("Instalador de EmbroideryCraft")),
            style,
            80,
            60,
            656,
            566,
            HWND::default(),
            HMENU::default(),
            HINSTANCE(instance.0),
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(_) => return,
        };

        build_ui(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = InvalidateRect(hwnd, None, true);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    unsafe fn add_font(size: i32, weight: i32) -> HFONT {
        CreateFontW(
            size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            0,
            0,
            CLEARTYPE_QUALITY.0 as u32,
            0,
            w!("Segoe UI"),
        )
    }

    unsafe fn child(
        parent: HWND,
        class: PCWSTR,
        text: &str,
        style: WINDOW_STYLE,
        (x, y, w, h): (i32, i32, i32, i32),
        id: usize,
        font: HFONT,
    ) -> HWND {
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(text),
            style | WS_CHILD_VIS,
            x,
            y,
            w,
            h,
            parent,
            HMENU(id as isize as *mut core::ffi::c_void),
            HINSTANCE::default(),
            None,
        )
        .unwrap_or_default();
        if !font.is_invalid() {
            SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }
        hwnd
    }

    unsafe fn build_ui(hwnd: HWND) {
        let cream_brush = CreateSolidBrush(CREAM);
        let navy_brush = CreateSolidBrush(NAVY);
        let f_title = add_font(-34, 700);
        let f_sub = add_font(-15, 400);
        let f_head = add_font(-21, 600);
        let f_body = add_font(-16, 400);
        let f_small = add_font(-13, 400);

        let title = child(hwnd, w!("STATIC"), "EmbroideryCraft", SS_LEFT, (26, 16, 420, 40), 0, f_title);
        let subtitle = child(hwnd, w!("STATIC"), t("Instalador para Windows"), SS_LEFT, (28, 58, 420, 22), 0, f_sub);
        let version = child(hwnd, w!("STATIC"), "", SS_RIGHT, (430, 26, 190, 24), 0, f_sub);
        let heading = child(hwnd, w!("STATIC"), "", SS_LEFT, (26, 112, 592, 30), 0, f_head);
        let body = child(hwnd, w!("STATIC"), "", SS_LEFT, (26, 148, 592, 58), 0, f_body);
        let dest_label = child(hwnd, w!("STATIC"), t("Carpeta de instalación:"), SS_LEFT, (26, 216, 300, 18), 0, f_small);
        let dest = child(hwnd, w!("STATIC"), "", SS_LEFT, (26, 236, 462, 24), 0, f_body);
        let browse = child(hwnd, w!("BUTTON"), t("Cambiar…"), BS_PUSHBUTTON, (500, 230, 118, 30), ID_BROWSE, f_body);
        let shortcut = child(
            hwnd,
            w!("BUTTON"),
            t("Crear un acceso directo en el escritorio"),
            BS_AUTOCHECKBOX,
            (26, 276, 560, 26),
            ID_SHORTCUT,
            f_body,
        );
        SendMessageW(shortcut, BM_SETCHECK, WPARAM(BST_CHECKED as usize), LPARAM(0));
        let status = child(hwnd, w!("STATIC"), "", SS_LEFT, (26, 312, 592, 42), 0, f_body);
        let footer = child(
            hwnd,
            w!("STATIC"),
            t("Se instala en tu carpeta de usuario; no hacen falta permisos de administrador."),
            SS_LEFT,
            (26, 402, 592, 20),
            0,
            f_small,
        );
        let install = child(hwnd, w!("BUTTON"), t("Instalar"), BS_DEFPUSHBUTTON, (392, 462, 226, 40), ID_INSTALL, f_body);
        let cancel = child(hwnd, w!("BUTTON"), t("Cancelar"), BS_PUSHBUTTON, (286, 462, 94, 40), ID_CANCEL, f_body);

        let source = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let package = comun::package_version(&source);
        let destination = comun::registered_install_dir()
            .map(|path| comun::clean_dir(&path))
            .unwrap_or_else(comun::default_install_dir);
        let installed = comun::installed_version(&destination);
        let init_error = if !source.join(comun::APP_EXE).is_file() {
            Some(
                t("No se encontró EmbroideryCraft.exe junto al instalador.\n\nExtrae el ZIP completo y ejecuta «Instalar EmbroideryCraft.exe» desde esa carpeta.")
                    .to_string(),
            )
        } else if !source.join(comun::UNINSTALLER_EXE).is_file() {
            Some(
                t("Falta «Desinstalar EmbroideryCraft.exe» junto al instalador.\n\nExtrae de nuevo el ZIP completo.")
                    .to_string(),
            )
        } else if package.is_none() {
            Some(
                t("No se pudo leer la versión de EmbroideryCraft.exe.\n\nDescarga de nuevo el paquete.")
                    .to_string(),
            )
        } else {
            None
        };

        let ui = Ui {
            hwnd,
            title,
            subtitle,
            version,
            heading,
            body,
            dest_label,
            dest,
            status,
            footer,
            install,
            cancel,
            browse,
            shortcut,
            source,
            destination,
            package,
            installed,
            phase: Phase::Ready,
            progress: 0.0,
            warnings: Vec::new(),
            error: None,
            init_error,
            cream_brush,
            navy_brush,
            fonts: vec![f_title, f_sub, f_head, f_body, f_small],
        };
        UI.with(|slot| *slot.borrow_mut() = Some(ui));
        refresh();
    }

    fn set_text(hwnd: HWND, text: &str) {
        unsafe {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(text));
        }
    }

    /// Texto principal y estado de los controles según la fase.
    fn refresh() {
        UI.with(|slot| {
            let mut guard = slot.borrow_mut();
            let Some(ui) = guard.as_mut() else {
                return;
            };
            let pkg = ui
                .package
                .as_ref()
                .map(|v| format!(" {v}"))
                .unwrap_or_default();
            set_text(ui.version, pkg.trim());
            set_text(ui.dest, &ui.destination.display().to_string());

            if let Some(problem) = &ui.init_error {
                set_text(ui.heading, t("No se puede instalar"));
                set_text(ui.body, problem);
                set_text(ui.status, "");
                set_text(ui.footer, "");
                set_text(ui.cancel, t("Cerrar"));
                set_text(ui.install, t("Instalar"));
                for h in [ui.install, ui.browse, ui.shortcut, ui.dest_label, ui.dest] {
                    unsafe {
                        let _ = EnableWindow(h, false);
                    }
                }
                unsafe {
                    let _ = EnableWindow(ui.browse, false);
                }
                return;
            }

            match ui.phase {
                Phase::Ready => {
                    let action = ui
                        .package
                        .as_ref()
                        .map(|package| comun::action(ui.installed.as_ref(), package));
                    let (heading, body, button) = match action {
                        Some(comun::Action::Install) => (
                            tf("Instalar EmbroideryCraft{}", &[&pkg]),
                            t("Se copiarán los archivos del programa, se crearán los accesos \
                             directos y podrás desinstalarlo desde «Aplicaciones instaladas».")
                                .to_string(),
                            t("Instalar").to_string(),
                        ),
                        Some(comun::Action::Update) => (
                            tf("Actualizar EmbroideryCraft{}", &[&pkg]),
                            tf(
                                "Tienes instalada la versión {}. Se conservarán tus diseños, \
                                 preferencias y la lista de recientes.",
                                &[&ui.installed
                                    .as_ref()
                                    .map(|v| v.to_string())
                                    .unwrap_or_default()],
                            ),
                            t("Actualizar").to_string(),
                        ),
                        Some(comun::Action::Reinstall) => (
                            tf("Reinstalar EmbroideryCraft{}", &[&pkg]),
                            t("Esta versión ya está instalada. Puedes volver a copiar los \
                             archivos para reparar la instalación.")
                                .to_string(),
                            t("Reinstalar").to_string(),
                        ),
                        _ => (
                            format!("EmbroideryCraft{pkg}"),
                            t("Preparado para instalar.").to_string(),
                            t("Instalar").to_string(),
                        ),
                    };
                    set_text(ui.heading, &heading);
                    set_text(ui.body, &body);
                    set_text(ui.install, &button);
                    set_text(ui.cancel, t("Cancelar"));
                    set_text(ui.status, "");
                    set_text(
                        ui.footer,
                        t("Se instala en tu carpeta de usuario; no hacen falta permisos de administrador."),
                    );
                    for h in [ui.install, ui.browse, ui.shortcut, ui.dest_label, ui.dest] {
                        unsafe {
                            let _ = EnableWindow(h, true);
                        }
                    }
                    set_text(ui.cancel, t("Cancelar"));
                }
                Phase::Working => {
                    set_text(ui.heading, t("Instalando EmbroideryCraft…"));
                    set_text(ui.body, t("Copia los archivos, crea los accesos y registra el desinstalador."));
                    set_text(ui.install, t("Instalar"));
                    for h in [ui.install, ui.browse, ui.shortcut, ui.cancel] {
                        unsafe {
                            let _ = EnableWindow(h, false);
                        }
                    }
                }
                Phase::Done => {
                    set_text(ui.heading, &tf("EmbroideryCraft{} está listo", &[&pkg]));
                    let extra = if ui.warnings.is_empty() {
                        String::new()
                    } else {
                        format!("\n\n{}", tf("Aviso: {}", &[&ui.warnings.join(" ")]))
                    };
                    set_text(
                        ui.body,
                        &tf(
                            "La instalación terminó correctamente.\nBusca EmbroideryCraft en el menú Inicio.{}",
                            &[&extra],
                        ),
                    );
                    set_text(ui.status, "");
                    set_text(ui.install, t("Abrir EmbroideryCraft"));
                    set_text(ui.cancel, t("Cerrar"));
                    for h in [ui.install, ui.cancel] {
                        unsafe {
                            let _ = EnableWindow(h, true);
                        }
                    }
                    for h in [ui.browse, ui.shortcut] {
                        unsafe {
                            let _ = EnableWindow(h, false);
                        }
                    }
                }
                Phase::Failed => {
                    set_text(ui.heading, t("No se pudo instalar"));
                    let message = ui.error.clone().unwrap_or_else(|| t("Error desconocido.").into());
                    set_text(ui.body, &message);
                    set_text(ui.status, "");
                    set_text(ui.install, t("Reintentar"));
                    set_text(ui.cancel, t("Cerrar"));
                    for h in [ui.install, ui.browse, ui.shortcut, ui.cancel, ui.dest_label, ui.dest] {
                        unsafe {
                            let _ = EnableWindow(h, true);
                        }
                    }
                }
            }
        });
    }

    unsafe fn start_install() {
        let (source, destination, package, desktop) = UI.with(|slot| {
            let guard = slot.borrow();
            let Some(ui) = guard.as_ref() else {
                return (PathBuf::new(), PathBuf::new(), None, false);
            };
            let desktop =
                SendMessageW(ui.shortcut, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == BST_CHECKED;
            (
                ui.source.clone(),
                ui.destination.clone(),
                ui.package.clone(),
                desktop,
            )
        });
        let Some(package) = package else {
            return;
        };
        if let Some(problem) = comun::destination_problem(&source, &destination) {
            comun::message::error(problem, t("Instalador de EmbroideryCraft"));
            return;
        }
        let hwnd = UI.with(|slot| slot.borrow().as_ref().map(|ui| ui.hwnd).unwrap_or_default());
        UI.with(|slot| {
            if let Some(ui) = slot.borrow_mut().as_mut() {
                ui.phase = Phase::Working;
                ui.progress = 0.0;
                ui.error = None;
            }
        });
        refresh();
        let _ = InvalidateRect(hwnd, None, true);

        let hwnd = SendHwnd(hwnd);
        std::thread::spawn(move || {
            let request = comun::InstallRequest {
                source,
                destination,
                version: package,
                desktop_shortcut: desktop,
            };
            let result = comun::install(&request, &mut |text, fraction| {
                let payload = Box::new(text.to_string());
                unsafe {
                    PostMessageW(
                        hwnd.raw(),
                        WM_PROGRESS,
                        WPARAM((fraction.clamp(0.0, 1.0) * 1000.0) as usize),
                        LPARAM(Box::into_raw(payload) as isize),
                    )
                    .ok();
                }
            });
            let payload = Box::new(result.map(|report| report.warnings));
            unsafe {
                PostMessageW(
                    hwnd.raw(),
                    WM_DONE,
                    WPARAM(0),
                    LPARAM(Box::into_raw(payload) as isize),
                )
                .ok();
            }
        });
    }

    unsafe fn paint(hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let Some((cream, navy)) = UI.with(|slot| {
            slot.try_borrow().ok().and_then(|guard| {
                guard
                    .as_ref()
                    .map(|ui| (ui.cream_brush, ui.navy_brush))
            })
        }) else {
            let _ = EndPaint(hwnd, &ps);
            return;
        };
        let _ = FillRect(hdc, &client, cream);
        let header = RECT {
            left: 0,
            top: 0,
            right: client.right,
            bottom: 96,
        };
        let _ = FillRect(hdc, &header, navy);
        let accent = CreateSolidBrush(colorref(RED_RGB));
        let line = RECT {
            left: 0,
            top: 96,
            right: client.right,
            bottom: 99,
        };
        let _ = FillRect(hdc, &line, accent);
        let _ = DeleteObject(HGDIOBJ(accent.0));

        let (phase, progress) = UI.with(|slot| {
            slot.try_borrow()
                .ok()
                .and_then(|guard| guard.as_ref().map(|ui| (ui.phase, ui.progress)))
                .unwrap_or((Phase::Ready, 0.0))
        });
        if phase == Phase::Working || phase == Phase::Done {
            let track = RECT {
                left: 26,
                top: 366,
                right: client.right - 26,
                bottom: 376,
            };
            let border = CreateSolidBrush(NAVY);
            let _ = FillRect(hdc, &track, border);
            let _ = DeleteObject(HGDIOBJ(border.0));
            let inner = RECT {
                left: 27,
                top: 367,
                right: client.right - 27,
                bottom: 375,
            };
            let _ = FillRect(hdc, &inner, cream);
            let width = (inner.right - inner.left) as f32 * progress.clamp(0.0, 1.0);
            let fill = RECT {
                left: inner.left,
                top: inner.top,
                right: inner.left + width as i32,
                bottom: inner.bottom,
            };
            let bar = CreateSolidBrush(colorref(RED_RGB));
            let _ = FillRect(hdc, &fill, bar);
            let _ = DeleteObject(HGDIOBJ(bar.0));
        }
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe fn shutdown() {
        UI.with(|slot| {
            if let Some(ui) = slot.borrow_mut().take() {
                for font in ui.fonts {
                    let _ = DeleteObject(HGDIOBJ(font.0));
                }
                let _ = DeleteObject(HGDIOBJ(ui.cream_brush.0));
                let _ = DeleteObject(HGDIOBJ(ui.navy_brush.0));
            }
        });
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PAINT => {
                paint(hwnd);
                LRESULT(0)
            }
            WM_CTLCOLORSTATIC => {
                let hdc = HDC(wparam.0 as isize as *mut core::ffi::c_void);
                let target = HWND(lparam.0 as *mut core::ffi::c_void);
                let Some((brush, color)) = UI.with(|slot| {
                    slot.try_borrow().ok().and_then(|guard| {
                        guard.as_ref().map(|ui| {
                            if [ui.title, ui.subtitle, ui.version].contains(&target) {
                                (ui.navy_brush, WHITE)
                            } else {
                                (ui.cream_brush, NAVY)
                            }
                        })
                    })
                }) else {
                    return LRESULT(0);
                };
                let _ = SetTextColor(hdc, color);
                let _ = SetBkMode(hdc, TRANSPARENT);
                LRESULT(brush.0 as isize)
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                let phase = UI.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|ui| ui.phase)
                        .unwrap_or(Phase::Ready)
                });
                match id {
                    ID_INSTALL => match phase {
                        Phase::Done => {
                            let destination = UI.with(|slot| {
                                slot.borrow()
                                    .as_ref()
                                    .map(|ui| ui.destination.clone())
                                    .unwrap_or_default()
                            });
                            if let Err(error) = comun::launch_app(&destination) {
                                comun::message::error(&error, t("Instalador de EmbroideryCraft"));
                            } else {
                                let _ = DestroyWindow(hwnd);
                            }
                        }
                        Phase::Working => {}
                        _ => start_install(),
                    },
                    ID_CANCEL => {
                        if phase != Phase::Working {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                    ID_BROWSE => {
                        if phase == Phase::Ready {
                            let start = UI.with(|slot| {
                                slot.borrow()
                                    .as_ref()
                                    .map(|ui| ui.destination.clone())
                                    .unwrap_or_default()
                            });
                            let start = if start.is_dir() {
                                start
                            } else {
                                start
                                    .parent()
                                    .map(Path::to_path_buf)
                                    .unwrap_or_else(|| PathBuf::from("C:\\"))
                            };
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title(t("Elegir carpeta de instalación"))
                                .set_directory(start)
                                .pick_folder()
                            {
                                UI.with(|slot| {
                                    if let Some(ui) = slot.borrow_mut().as_mut() {
                                        ui.destination = comun::clean_dir(&folder);
                                        ui.installed =
                                            comun::installed_version(&ui.destination);
                                    }
                                });
                                refresh();
                                let _ = InvalidateRect(hwnd, None, true);
                            }
                        }
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_PROGRESS => {
                let text = Box::from_raw(lparam.0 as *mut String);
                let fraction = wparam.0 as f32 / 1000.0;
                UI.with(|slot| {
                    if let Some(ui) = slot.borrow_mut().as_mut() {
                        ui.progress = fraction;
                        set_text(ui.status, &text);
                    }
                });
                let _ = InvalidateRect(hwnd, None, true);
                LRESULT(0)
            }
            WM_DONE => {
                let result = Box::from_raw(lparam.0 as *mut Result<Vec<String>, String>);
                UI.with(|slot| {
                    if let Some(ui) = slot.borrow_mut().as_mut() {
                        match *result {
                            Ok(warnings) => {
                                ui.phase = Phase::Done;
                                ui.progress = 1.0;
                                ui.warnings = warnings;
                                ui.error = None;
                            }
                            Err(error) => {
                                ui.phase = Phase::Failed;
                                ui.progress = 0.0;
                                ui.error = Some(error);
                            }
                        }
                    }
                });
                refresh();
                let _ = InvalidateRect(hwnd, None, true);
                LRESULT(0)
            }
            WM_SETFONT => DefWindowProcW(hwnd, msg, wparam, lparam),
            WM_CLOSE => {
                let phase = UI.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .map(|ui| ui.phase)
                        .unwrap_or(Phase::Ready)
                });
                if phase != Phase::Working {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                shutdown();
                windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
