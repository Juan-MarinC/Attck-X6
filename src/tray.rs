//! Segundo plano: ícono en la bandeja (Abrir / Salir), instancia única e inicio con Windows.
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::OnceLock;

use eframe::egui;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW, FindWindowW, GetCursorPos,
    GetMessageW, GetSystemMetrics, IsIconic, LoadImageW, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    ShowWindow, TrackPopupMenu, IMAGE_ICON, MF_SEPARATOR, MF_STRING, MSG, SM_CXSMICON, SM_CYSMICON, SW_RESTORE, SW_SHOW,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
};

/// «Salir» pedido desde la bandeja: el cierre de la ventana ya no se cancela.
pub static QUIT: AtomicBool = AtomicBool::new(false);
/// La bandeja mostró la ventana por su cuenta: la interfaz sincroniza el estado de winit.
pub static SHOWN: AtomicBool = AtomicBool::new(false);
static MAIN: AtomicIsize = AtomicIsize::new(0);
static TRAY: AtomicIsize = AtomicIsize::new(0);
static TASKBAR: AtomicU32 = AtomicU32::new(0);
static CTX: OnceLock<egui::Context> = OnceLock::new();

const CLASS: &str = "X6ControlTray";
const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW: u32 = WM_APP + 2; // otra instancia pide mostrar la ventana
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "X6 Control";

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// false si ya hay otra instancia; con `show` le pide que muestre su ventana.
pub fn single_instance(show: bool) -> bool {
    unsafe {
        // el mutex vive hasta que termina el proceso
        CreateMutexW(std::ptr::null(), 0, wide(r"Local\X6Control").as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let other = FindWindowW(wide(CLASS).as_ptr(), std::ptr::null());
        if show && !other.is_null() {
            PostMessageW(other, WM_SHOW, 0, 0);
        }
        false
    }
}

fn notify(op: u32) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = TRAY.load(Ordering::Relaxed) as HWND;
        nid.uID = 1;
        if op == NIM_ADD {
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            // ícono 1 del .exe (build.rs) al tamaño pequeño del sistema
            nid.hIcon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON,
                                   GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0) as _;
            for (d, s) in nid.szTip.iter_mut().zip("X6 Control".encode_utf16()) {
                *d = s;
            }
        }
        Shell_NotifyIconW(op, &nid);
    }
}

fn show() {
    unsafe {
        let w = MAIN.load(Ordering::Relaxed) as HWND;
        ShowWindow(w, if IsIconic(w) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(w);
    }
    SHOWN.store(true, Ordering::Relaxed);
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

fn menu(hwnd: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        AppendMenuW(m, MF_STRING, 1, wide("Abrir X6 Control").as_ptr());
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(m, MF_STRING, 2, wide("Salir").as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd); // sin esto el menú no se cierra al hacer clic fuera
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null());
        DestroyMenu(m);
        match cmd {
            1 => show(),
            2 => {
                QUIT.store(true, Ordering::Relaxed);
                PostMessageW(MAIN.load(Ordering::Relaxed) as HWND, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY if lp as u32 == WM_LBUTTONUP => show(),
        WM_TRAY if lp as u32 == WM_RBUTTONUP => menu(hwnd),
        WM_SHOW => show(),
        m if m != 0 && m == TASKBAR.load(Ordering::Relaxed) => notify(NIM_ADD), // el Explorador se reinició
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

/// Crea el ícono en un hilo propio. `main` es el HWND de la ventana principal.
pub fn spawn(main: isize, ctx: egui::Context) {
    MAIN.store(main, Ordering::Relaxed);
    let _ = CTX.set(ctx);
    std::thread::spawn(|| unsafe {
        let class = wide(CLASS);
        let hinst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        // ventana normal pero nunca visible: el menú necesita poder pasar a primer plano
        let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(),
                                   std::ptr::null_mut(), hinst, std::ptr::null());
        TRAY.store(hwnd as isize, Ordering::Relaxed);
        TASKBAR.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
        notify(NIM_ADD);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    });
}

/// Quita el ícono al salir (si no, queda hasta que se pasa el puntero por encima).
pub fn remove() {
    if TRAY.load(Ordering::Relaxed) != 0 {
        notify(NIM_DELETE);
    }
}

// ---------- inicio con Windows ----------
fn read_value(sub: &str, name: &str) -> bool {
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(sub).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ,
                     std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == 0
    }
}

fn write_value(sub: &str, name: &str, data: Option<&str>) -> Result<(), String> {
    let r = unsafe {
        match data {
            Some(d) => {
                let d = wide(d);
                RegSetKeyValueW(HKEY_CURRENT_USER, wide(sub).as_ptr(), wide(name).as_ptr(), REG_SZ, d.as_ptr() as _, (d.len() * 2) as u32)
            }
            None => match RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(sub).as_ptr(), wide(name).as_ptr()) {
                ERROR_FILE_NOT_FOUND => 0,
                e => e,
            },
        }
    };
    if r == 0 { Ok(()) } else { Err(format!("error {r} del registro")) }
}

pub fn autostart() -> bool { read_value(RUN, RUN_NAME) }

/// Arranca oculto en la bandeja al iniciar sesión.
pub fn set_autostart(on: bool) -> Result<(), String> {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let exe = String::from_utf16_lossy(&buf[..n]);
    write_value(RUN, RUN_NAME, on.then(|| format!("\"{exe}\" --tray")).as_deref())
}

#[cfg(test)]
mod tests {
    #[test]
    fn registry_value_roundtrip() {
        let sub = r"Software\X6ControlTest";
        super::write_value(sub, "v", Some("\"C:\\x.exe\" --tray")).unwrap();
        assert!(super::read_value(sub, "v"));
        super::write_value(sub, "v", None).unwrap();
        assert!(!super::read_value(sub, "v"));
        super::write_value(sub, "v", None).unwrap(); // borrar lo que no existe no es error
        unsafe { windows_sys::Win32::System::Registry::RegDeleteKeyW(windows_sys::Win32::System::Registry::HKEY_CURRENT_USER, super::wide(sub).as_ptr()) };
    }
}
