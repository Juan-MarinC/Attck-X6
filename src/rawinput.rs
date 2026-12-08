//! Raw Input de Windows en un hilo propio: un evento por cada report HID del mouse, sin aceleración.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Instant;

use eframe::egui;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEMOUSE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, HWND_MESSAGE, MSG, WM_INPUT,
    WNDCLASSW,
};

// usButtonFlags
pub const L_DOWN: u16 = 0x0001;
pub const L_UP: u16 = 0x0002;
pub const WHEEL: u16 = 0x0400;
pub const HWHEEL: u16 = 0x0800;
/// (bit de pulsar, bit de soltar) por botón: izquierdo, derecho, central, atrás, adelante.
pub const BUTTONS: [(u16, u16); 5] = [(0x0001, 0x0002), (0x0004, 0x0008), (0x0010, 0x0020), (0x0040, 0x0080), (0x0100, 0x0200)];

pub struct RawEvent {
    pub t: Instant,
    pub dx: i32,
    pub dy: i32,
    pub flags: u16,
    pub wheel: i16,
    /// (VID, PID) del mouse que envió el evento, si Windows lo informa.
    pub ids: Option<(u16, u16)>,
}

struct State {
    tx: Sender<RawEvent>,
    ctx: egui::Context,
    enabled: Arc<AtomicBool>,
    ids: HashMap<isize, Option<(u16, u16)>>,
}

thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

/// VID y PID desde el nombre de interfaz: USB «VID_1D57&PID_FA60» o Bluetooth «VID&0002046D_PID&B023».
pub fn ids_in(name: &str) -> Option<(u16, u16)> {
    let up = name.to_uppercase();
    let hex = |tag: &str, skip: usize| {
        let i = up.find(tag)? + tag.len() + skip;
        u16::from_str_radix(up.get(i..i + 4)?, 16).ok()
    };
    Some((hex("VID_", 0).or_else(|| hex("VID&", 4))?, hex("PID_", 0).or_else(|| hex("PID&", 0))?))
}

fn device_ids(hdev: isize) -> Option<(u16, u16)> {
    let mut n = 0u32;
    unsafe {
        GetRawInputDeviceInfoW(hdev as _, RIDI_DEVICENAME, std::ptr::null_mut(), &mut n);
        let mut buf = vec![0u16; n as usize + 1];
        GetRawInputDeviceInfoW(hdev as _, RIDI_DEVICENAME, buf.as_mut_ptr() as _, &mut n);
        ids_in(&String::from_utf16_lossy(&buf))
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        STATE.with_borrow_mut(|st| {
            let Some(st) = st.as_mut() else { return };
            if !st.enabled.load(Ordering::Relaxed) {
                return;
            }
            let mut raw: RAWINPUT = std::mem::zeroed();
            let mut size = std::mem::size_of::<RAWINPUT>() as u32;
            let got = GetRawInputData(lp as _, RID_INPUT, &mut raw as *mut _ as _, &mut size,
                                      std::mem::size_of::<RAWINPUTHEADER>() as u32);
            if got == 0 || got == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE {
                return;
            }
            let m = raw.data.mouse;
            let flags = m.Anonymous.Anonymous.usButtonFlags;
            let hdev = raw.header.hDevice as isize;
            let ids = *st.ids.entry(hdev).or_insert_with(|| device_ids(hdev));
            let wheel = if flags & (WHEEL | HWHEEL) != 0 { m.Anonymous.Anonymous.usButtonData as i16 } else { 0 };
            let _ = st.tx.send(RawEvent { t: Instant::now(), dx: m.lLastX, dy: m.lLastY, flags, wheel, ids });
            st.ctx.request_repaint();
        });
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Arranca el hilo. Los eventos solo se envían mientras `enabled` es true (página de Tests visible).
pub fn spawn(tx: Sender<RawEvent>, ctx: egui::Context, enabled: Arc<AtomicBool>) {
    std::thread::spawn(move || unsafe {
        STATE.set(Some(State { tx, ctx, enabled, ids: HashMap::new() }));
        let class: Vec<u16> = "X6RawInput\0".encode_utf16().collect();
        let hinst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE,
                                   std::ptr::null_mut(), hinst, std::ptr::null());
        // INPUTSINK: recibe datos aunque la ventana oculta no tenga el foco (filtramos por foco en la interfaz)
        let dev = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x02, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
        RegisterRawInputDevices(&dev, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_from_interface_name() {
        assert_eq!(super::ids_in(r"\\?\HID#VID_1D57&PID_FA60&MI_00#7&abc#{378de44c}"), Some((0x1D57, 0xFA60)));
        assert_eq!(super::ids_in(r"\\?\HID#{00001124-0000}_VID&0002046d_PID&b023#9"), Some((0x046D, 0xB023))); // Bluetooth
        assert_eq!(super::ids_in(r"\\?\ACPI#PNP0F13#4&1bd7f811&0"), None);
    }
}
