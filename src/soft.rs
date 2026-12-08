//! Capa de software global: reasigna botones de cualquier mouse con un gancho de Windows (WH_MOUSE_LL)
//! y ejecuta la acción con SendInput. Funciona con cualquier marca mientras X6 Control esté abierto.
//! Windows no dice qué mouse generó el evento: las reasignaciones valen para todos los mouse.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, SetWindowsHookExW, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::data::{ButtonCfg, Profile, DEFAULT_ACTIONS};
use crate::protocol::{MacroEvent, KEY_COMBO, MACRO};

/// Ranuras reasignables por software (mismos números que el X6). El izquierdo nunca: evita quedarse sin clic.
pub const SLOTS: [usize; 6] = [1, 2, 17, 16, 6, 7];

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    /// 1 izquierdo, 2 derecho, 3 central, 4 adelante, 5 atrás: se mantiene mientras el botón se mantiene.
    Button(u8),
    Double,
    Wheel(i32),
    HWheel(i32),
    /// (tecla virtual, extendida): se pulsan en orden y se sueltan al revés.
    Keys(Vec<(u16, bool)>),
    Lock,
    Macro { events: Vec<MacroEvent>, mode: u8, repeat: u32 },
    Disabled,
}

const CTRL: (u16, bool) = (0xA2, false);
const ALT: (u16, bool) = (0xA4, false);
const SHIFT: (u16, bool) = (0xA0, false);
const WIN: (u16, bool) = (0x5B, true);

/// Acción fija del catálogo, si se puede ejecutar sin el firmware del mouse.
fn act_of(aid: u8) -> Option<Act> {
    let keys = |k: &[(u16, bool)]| Some(Act::Keys(k.to_vec()));
    let ctrl = |vk: u16| keys(&[CTRL, (vk, false)]);
    let media = |vk: u16| keys(&[(vk, true)]);
    match aid {
        0 => Some(Act::Disabled),
        1..=5 => Some(Act::Button(aid)),
        9 => Some(Act::Double),
        11 => Some(Act::Wheel(120)),
        12 => Some(Act::Wheel(-120)),
        13 => Some(Act::HWheel(-120)),
        14 => Some(Act::HWheel(120)),
        32 => ctrl(0x58), 33 => ctrl(0x43), 34 => ctrl(0x56), 35 => ctrl(0x4F), 36 => ctrl(0x53), 37 => ctrl(0x46),
        38 => ctrl(0x59), 39 => ctrl(0x5A), 40 => ctrl(0x41), 41 => ctrl(0x50), 47 => ctrl(0x4E), 48 => ctrl(0xBB), 49 => ctrl(0xBD),
        42 => keys(&[ALT, (0x73, false)]),
        43 => keys(&[ALT, (0x09, false)]),
        44 => keys(&[WIN, (0x44, false)]),
        45 => keys(&[WIN, (0x52, false)]),
        46 => Some(Act::Lock), // Win+L no se puede simular: se usa LockWorkStation
        50 => media(0x2C),
        64 => media(0xB5), 65 => media(0xB3), 66 => media(0xB2), 67 => media(0xB1), 68 => media(0xB0),
        69 => media(0xAF), 70 => media(0xAE), 71 => media(0xAD),
        80 => media(0xAC), 81 => media(0xAB), 82 => media(0xA7), 83 => media(0xA6), 84 => media(0xA9),
        85 => media(0xA8), 86 => media(0xAA), 87 => media(0xB4), 88 => media(0xB7), 89 => media(0xB6),
        _ => None, // DPI, perfiles, luces, fuego rápido y easy aim dependen del firmware
    }
}

/// La acción se puede usar en la capa de software.
pub fn supported(aid: u8) -> bool {
    matches!(aid, KEY_COMBO | MACRO) || act_of(aid).is_some()
}

/// HID Usage (teclado) -> (tecla virtual de Windows, extendida).
pub fn vk_of(usage: u8) -> Option<(u16, bool)> {
    let vk: u16 = match usage {
        0x04..=0x1D => 0x41 + (usage - 0x04) as u16,
        0x1E..=0x26 => 0x31 + (usage - 0x1E) as u16,
        0x27 => 0x30,
        0x3A..=0x45 => 0x70 + (usage - 0x3A) as u16,
        0x59..=0x61 => 0x61 + (usage - 0x59) as u16,
        0x58 => return Some((0x0D, true)), // Enter del teclado numérico
        _ => match usage {
            0x28 => 0x0D, 0x29 => 0x1B, 0x2A => 0x08, 0x2B => 0x09, 0x2C => 0x20, 0x2D => 0xBD, 0x2E => 0xBB,
            0x2F => 0xDB, 0x30 => 0xDD, 0x31 => 0xDC, 0x33 => 0xBA, 0x34 => 0xDE, 0x35 => 0xC0, 0x36 => 0xBC,
            0x37 => 0xBE, 0x38 => 0xBF, 0x39 => 0x14, 0x46 => 0x2C, 0x47 => 0x91, 0x48 => 0x13, 0x49 => 0x2D,
            0x4A => 0x24, 0x4B => 0x21, 0x4C => 0x2E, 0x4D => 0x23, 0x4E => 0x22, 0x4F => 0x27, 0x50 => 0x25,
            0x51 => 0x28, 0x52 => 0x26, 0x53 => 0x90, 0x54 => 0x6F, 0x55 => 0x6A, 0x56 => 0x6D, 0x57 => 0x6B,
            0x62 => 0x60, 0x63 => 0x6E, 0x64 => 0xE2, 0x65 => 0x5D, 0xE0 => 0xA2, 0xE1 => 0xA0, 0xE2 => 0xA4,
            0xE3 => 0x5B, 0xE4 => 0xA3, 0xE5 => 0xA1, 0xE6 => 0xA5, 0xE7 => 0x5C,
            _ => return None,
        },
    };
    let ext = matches!(vk, 0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5 | 0xA6..=0xB7);
    Some((vk, ext))
}

fn act_for(cfg: &ButtonCfg, p: &Profile) -> Option<Act> {
    match cfg.action {
        KEY_COMBO => {
            let mut keys: Vec<(u16, bool)> = [(1, CTRL), (2, SHIFT), (4, ALT), (8, WIN)].iter()
                .filter(|(bit, _)| cfg.modifiers & bit != 0).map(|(_, k)| *k).collect();
            if cfg.key != 0 {
                keys.push(vk_of(cfg.key)?);
            }
            (!keys.is_empty()).then_some(Act::Keys(keys))
        }
        MACRO => {
            let events = p.macros.get(cfg.macro_name.as_ref()?)?.events.clone();
            (!events.is_empty()).then_some(Act::Macro { events, mode: cfg.mode, repeat: cfg.repeat.max(1) })
        }
        a => act_of(a),
    }
}

/// Ranuras con una acción distinta de la normal del botón, ya traducidas.
pub fn resolve(p: &Profile) -> Vec<(usize, Act)> {
    SLOTS.iter().filter_map(|&slot| {
        let cfg = &p.soft[slot];
        (*cfg != ButtonCfg::action(DEFAULT_ACTIONS[slot])).then(|| act_for(cfg, p).map(|a| (slot, a))).flatten()
    }).collect()
}

/// Mensaje del gancho -> (ranura, pulsado). La rueda solo «pulsa».
pub fn decide(msg: u32, data: u32) -> Option<(usize, bool)> {
    Some(match msg {
        WM_RBUTTONDOWN => (1, true),
        WM_RBUTTONUP => (1, false),
        WM_MBUTTONDOWN => (2, true),
        WM_MBUTTONUP => (2, false),
        WM_XBUTTONDOWN | WM_XBUTTONUP => (if data >> 16 == 1 { 7 } else { 6 }, msg == WM_XBUTTONDOWN), // XBUTTON1 = atrás
        WM_MOUSEWHEEL => (if (data >> 16) as u16 as i16 > 0 { 17 } else { 16 }, true),
        _ => return None,
    })
}

// ---------- gancho global: decide rápido y delega (Windows lo quita si tarda) ----------
static MAPPED: AtomicU32 = AtomicU32::new(0);
static EVENTS: OnceLock<Sender<(usize, bool)>> = OnceLock::new();

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lp as *const MSLLHOOKSTRUCT);
        // Lo inyectado (por nosotros u otro programa) pasa tal cual: sin bucles
        if info.flags & LLMHF_INJECTED == 0 {
            if let Some((slot, down)) = decide(wp as u32, info.mouseData) {
                if MAPPED.load(Ordering::Relaxed) & (1 << slot) != 0 {
                    if let Some(tx) = EVENTS.get() {
                        let _ = tx.send((slot, down));
                    }
                    return 1; // el botón original no llega a Windows
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
}

#[derive(Default)]
pub struct Engine {
    table: Arc<RwLock<Vec<(usize, Act)>>>,
    started: bool,
}

impl Engine {
    /// Cambia las reasignaciones; el gancho se instala la primera vez que hay alguna.
    pub fn set(&mut self, table: Vec<(usize, Act)>) {
        let mask = table.iter().fold(0u32, |m, (s, _)| m | 1 << s);
        let empty = table.is_empty();
        *self.table.write().unwrap() = table;
        MAPPED.store(mask, Ordering::Relaxed);
        if !empty && !self.started {
            self.started = true;
            let (tx, rx) = mpsc::channel();
            let _ = EVENTS.set(tx);
            let table = self.table.clone();
            std::thread::spawn(move || executor(rx, table));
            std::thread::spawn(|| unsafe {
                if SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0).is_null() {
                    return;
                }
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            });
        }
    }
}

// ---------- ejecución ----------
fn send(inputs: &[INPUT]) {
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
}

fn mouse(flags: u32, data: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn key((vk, ext): (u16, bool), down: bool) -> INPUT {
    let flags = if ext { KEYEVENTF_EXTENDEDKEY } else { 0 } | if down { 0 } else { KEYEVENTF_KEYUP };
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn button(b: u8, down: bool) {
    let (d, u, data) = match b {
        1 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        2 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        3 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        4 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2), // XBUTTON2 = adelante
        _ => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
    };
    send(&[mouse(if down { d } else { u }, data)]);
}

fn keys(list: &[(u16, bool)], down: bool) {
    let inputs: Vec<INPUT> = if down { list.iter().map(|k| key(*k, true)).collect() } else { list.iter().rev().map(|k| key(*k, false)).collect() };
    send(&inputs);
}

/// Evento de macro: clics 0xF1..0xF5 o teclas por HID Usage.
fn macro_code(code: u8, down: bool) {
    match code {
        0xF1..=0xF3 => button(code - 0xF0, down),
        0xF4 => button(5, down),
        0xF5 => button(4, down),
        c => {
            if let Some(k) = vk_of(c) {
                send(&[key(k, down)]);
            }
        }
    }
}

/// Reproduce la macro `times` veces (None = hasta que `go` se apague) y suelta lo que quedara pulsado.
fn run_macro(events: Vec<MacroEvent>, times: Option<u32>, go: Arc<AtomicBool>) {
    let mut held: Vec<u8> = vec![];
    let mut n = 0;
    'run: while go.load(Ordering::Relaxed) && times.is_none_or(|t| n < t) {
        for e in &events {
            if !go.load(Ordering::Relaxed) {
                break 'run;
            }
            macro_code(e.code, e.down);
            if e.down { held.push(e.code) } else { held.retain(|c| *c != e.code) }
            for _ in 0..e.delay.min(60_000).div_ceil(10) {
                if !go.load(Ordering::Relaxed) {
                    break 'run;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        n += 1;
    }
    for c in held.into_iter().rev() {
        macro_code(c, false);
    }
    go.store(false, Ordering::Relaxed);
}

fn executor(rx: Receiver<(usize, bool)>, table: Arc<RwLock<Vec<(usize, Act)>>>) {
    let mut running: HashMap<usize, Arc<AtomicBool>> = HashMap::new(); // macros en curso por ranura
    for (slot, down) in rx {
        let Some(act) = table.read().unwrap().iter().find(|(s, _)| *s == slot).map(|(_, a)| a.clone()) else { continue };
        let tap = slot == 16 || slot == 17; // la rueda no tiene «soltar»: cada muesca pulsa y suelta
        match act {
            Act::Button(b) => {
                button(b, down);
                if tap {
                    button(b, false);
                }
            }
            Act::Keys(list) => {
                keys(&list, down);
                if tap {
                    keys(&list, false);
                }
            }
            Act::Double if down => {
                for _ in 0..2 {
                    button(1, true);
                    button(1, false);
                }
            }
            Act::Wheel(d) if down => send(&[mouse(MOUSEEVENTF_WHEEL, d)]),
            Act::HWheel(d) if down => send(&[mouse(MOUSEEVENTF_HWHEEL, d)]),
            Act::Lock if down => unsafe {
                windows_sys::Win32::System::Shutdown::LockWorkStation();
            },
            Act::Macro { events, mode, repeat } => {
                let busy = running.get(&slot).is_some_and(|g| g.load(Ordering::Relaxed));
                match (mode, down) {
                    (1, true) if busy => running[&slot].store(false, Ordering::Relaxed), // «hasta volver a pulsar»
                    (2, false) if busy => running[&slot].store(false, Ordering::Relaxed), // «mientras se mantiene»
                    (_, true) if !busy => {
                        let go = Arc::new(AtomicBool::new(true));
                        running.insert(slot, go.clone());
                        let times = if mode == 0 || tap { Some(if mode == 0 { repeat } else { 1 }) } else { None };
                        std::thread::spawn(move || run_macro(events, times, go));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{MacroDef, ACTION_GROUPS};

    #[test]
    fn hook_messages_map_to_slots() {
        assert_eq!(decide(WM_RBUTTONDOWN, 0), Some((1, true)));
        assert_eq!(decide(WM_MBUTTONUP, 0), Some((2, false)));
        assert_eq!(decide(WM_XBUTTONDOWN, 1 << 16), Some((7, true))); // atrás
        assert_eq!(decide(WM_XBUTTONUP, 2 << 16), Some((6, false))); // adelante
        assert_eq!(decide(WM_MOUSEWHEEL, (120u32) << 16), Some((17, true)));
        assert_eq!(decide(WM_MOUSEWHEEL, ((-120i16) as u16 as u32) << 16), Some((16, true)));
        assert_eq!(decide(0x0201, 0), None); // el izquierdo nunca se toca
    }

    #[test]
    fn keyboard_table_covers_capturable_keys() {
        for u in (0x04..=0x65u8).filter(|u| *u != 0x32).chain(0xE0..=0xE7) {
            assert!(vk_of(u).is_some(), "falta la tecla HID 0x{u:02X}");
        }
        assert_eq!(vk_of(0x52), Some((0x26, true))); // flecha arriba: extendida
        assert_eq!(vk_of(0x04), Some((0x41, false)));
    }

    #[test]
    fn only_firmware_actions_are_unsupported() {
        let firmware = [6, 7, 8, 10, 22, 54, 55, 56];
        for (aid, name) in ACTION_GROUPS.iter().flat_map(|(_, items)| items.iter()) {
            assert_eq!(supported(*aid), !firmware.contains(aid), "{name}");
        }
    }

    #[test]
    fn resolve_keeps_only_changed_slots() {
        let mut p = Profile::default();
        assert!(resolve(&p).is_empty(), "por defecto cada botón hace lo suyo");
        p.soft[7] = ButtonCfg { modifiers: 1, key: 0x06, ..ButtonCfg::action(KEY_COMBO) }; // atrás -> Ctrl+C
        p.macros.insert("m".into(), MacroDef { events: vec![MacroEvent { code: 0x04, down: true, delay: 10 }] });
        p.soft[2] = ButtonCfg { macro_name: Some("m".into()), ..ButtonCfg::action(MACRO) };
        p.soft[16] = ButtonCfg::action(6); // DPI: no se puede por software, se ignora
        let t = resolve(&p);
        assert_eq!(t.len(), 2);
        assert!(t.contains(&(7, Act::Keys(vec![CTRL, (0x43, false)]))));
        assert!(matches!(&t.iter().find(|x| x.0 == 2).unwrap().1, Act::Macro { repeat: 1, .. }));
    }
}
