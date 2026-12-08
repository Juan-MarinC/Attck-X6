//! Protocolo HID del Attack Shark X6, reconstruido descompilando X6.exe (ver re/).
//!
//! Todos los comandos son Feature Reports a la colección UsagePage 0x0B:
//! `[ID, longitud, 0x01, datos..., (checksum 16 bits big-endian = suma de bytes desde el 3)]`.

use serde::{Deserialize, Serialize};

pub const VID: u16 = 0x1D57;
pub const PID_WIRELESS: u16 = 0xFA60;
pub const PID_WIRED: u16 = 0xFA61;

pub const DPI_MIN: u32 = 50;
pub const DPI_MAX: u32 = 26000;
pub const DPI_STEP: u32 = 50;
pub const KEY_COMBO: u8 = 0x10;
pub const MACRO: u8 = 0x11;
pub const N_SLOTS: usize = 18;
const MACRO_MAX_PAIRS: usize = 50;
const MACRO_LONG_DELAY_MS: u32 = 1270;

pub const EV_DPI_STAGE: u16 = 0x1010;
pub const EV_POLLING: u16 = 0x2010;
pub const EV_STATUS: u16 = 0x4010;
pub const EV_ACK: u16 = 0x5010;
pub const EV_BATTERY: u16 = 0x6010;

#[derive(Deserialize, Clone, Debug)]
pub struct Performance {
    pub dpi: Vec<u32>,
    pub active: usize, // 1-based
    pub colors: Vec<[u8; 3]>,
    pub polling: u32,
    pub ripple: bool,
    pub angle_snap: bool,
    pub motion_sync: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MacroEvent {
    pub code: u8,
    pub down: bool,
    pub delay: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Slot {
    pub action: u8,
    #[serde(rename = "mod", default)]
    pub modifiers: u8,
    #[serde(default)]
    pub key: u8,
    #[serde(default)]
    pub events: Vec<MacroEvent>,
    #[serde(default)]
    pub mode: u8,
    #[serde(default = "one")]
    pub repeat: u32,
}

fn one() -> u32 {
    1
}

fn checksum(buf: &[u8], start: usize, end: usize) -> (u8, u8) {
    let s = buf[start..=end].iter().map(|&b| b as u32).sum::<u32>() & 0xFFFF;
    ((s >> 8) as u8, s as u8)
}

pub fn polling_value(hz: u32) -> Option<u8> {
    match hz {
        125 => Some(8),
        250 => Some(4),
        500 => Some(2),
        1000 => Some(1),
        _ => None,
    }
}

pub fn polling_hz(value: u16) -> Option<u32> {
    [125, 250, 500, 1000].into_iter().find(|&hz| polling_value(hz) == Some(value as u8))
}

/// Report 0x06 (9 bytes): valor = intervalo en ms y su complemento.
pub fn build_polling(hz: u32) -> Result<Vec<u8>, String> {
    let v = polling_value(hz).ok_or("polling debe ser 125, 250, 500 o 1000 Hz")?;
    Ok(vec![0x06, 0x09, 0x01, v, !v, 0, 0, 0, 0])
}

/// Report 0x04 (56 bytes), como FUN_004143a0.
pub fn build_dpi(p: &Performance) -> Result<Vec<u8>, String> {
    let n = p.dpi.len();
    if !(1..=8).contains(&n) {
        return Err("entre 1 y 8 niveles de DPI".into());
    }
    if !(1..=n).contains(&p.active) {
        return Err("nivel activo fuera de rango".into());
    }
    if let Some(d) = p.dpi.iter().find(|&&d| d % DPI_STEP != 0 || !(DPI_MIN..=DPI_MAX).contains(&d)) {
        return Err(format!("DPI {d}: debe ser múltiplo de {DPI_STEP} entre {DPI_MIN} y {DPI_MAX}"));
    }
    let mut buf = vec![0u8; 56];
    buf[..3].copy_from_slice(&[0x04, 0x38, 0x01]);
    buf[3] = p.angle_snap as u8;
    buf[6] = p.angle_snap as u8; // X6.exe escribe el mismo campo en los bytes 3 y 6
    buf[4] = p.ripple as u8;
    buf[5] = ((1u16 << n) - 1) as u8;
    buf[7] = p.motion_sync as u8;
    for (i, &d) in p.dpi.iter().enumerate() {
        let raw = d / DPI_STEP - 1;
        buf[8 + i] = raw as u8;
        buf[16 + i] = (raw >> 8) as u8;
    }
    buf[24] = p.active as u8;
    for (i, c) in p.colors.iter().take(8).enumerate() {
        buf[25 + 3 * i..28 + 3 * i].copy_from_slice(c);
    }
    buf[49] = 1;
    (buf[50], buf[51]) = checksum(&buf, 3, 49);
    Ok(buf)
}

/// Id de acción de X6.exe -> 3 bytes que recibe el firmware (tabla en VA 0x41d498).
fn action_bytes(aid: u8) -> Option<[u8; 3]> {
    Some(match aid {
        0 => [1, 0, 0], 1 => [2, 0, 0], 2 => [3, 0, 0], 3 => [4, 0, 0], 4 => [6, 0, 0], 5 => [5, 0, 0],
        9 => [7, 0, 0], 10 => [8, 0, 0], 11 => [9, 0, 0], 12 => [10, 0, 0], 13 => [11, 0, 0], 14 => [12, 0, 0],
        6 => [13, 0, 0], 7 => [14, 0, 0], 8 => [15, 0, 0], 16 => [17, 0, 0], 17 => [18, 0, 0],
        19 => [19, 0, 0], 115 => [20, 0, 0], 21 => [43, 0, 0], 22 => [16, 0, 3], 23 => [41, 0, 3],
        54 => [52, 0, 0], 55 => [53, 0, 0], 56 => [54, 0, 0], 52 => [60, 0, 0],
        64 => [21, 0, 0], 67 => [22, 0, 0], 68 => [23, 0, 0], 65 => [24, 0, 0], 66 => [25, 0, 0],
        71 => [26, 0, 0], 69 => [27, 0, 0], 70 => [28, 0, 0], 88 => [29, 0, 0], 87 => [30, 0, 0],
        81 => [17, 3, 18], 82 => [32, 0, 0], 83 => [33, 0, 0], 84 => [34, 0, 0], 89 => [35, 0, 0],
        85 => [36, 0, 0], 80 => [37, 0, 0], 86 => [38, 0, 0],
        32 => [17, 1, 27], 33 => [17, 1, 6], 34 => [17, 1, 25], 35 => [17, 1, 18], 47 => [17, 1, 17],
        36 => [17, 1, 22], 41 => [17, 1, 19], 37 => [17, 1, 9], 38 => [17, 1, 28], 39 => [17, 1, 29],
        48 => [17, 1, 46], 49 => [17, 1, 45], 40 => [17, 1, 4], 43 => [17, 4, 43], 44 => [17, 8, 7],
        42 => [17, 4, 61], 45 => [17, 8, 21], 46 => [17, 8, 15], 50 => [17, 10, 22],
        _ => return None,
    })
}

/// Report 0x08 (59 bytes): 18 ranuras de 3 bytes, como FUN_004149b0.
pub fn build_buttons(slots: &[Slot]) -> Result<Vec<u8>, String> {
    if slots.len() != N_SLOTS {
        return Err(format!("se esperan {N_SLOTS} ranuras"));
    }
    if !slots.iter().any(|s| s.action == 1) {
        return Err("al menos un botón debe ser clic izquierdo".into());
    }
    let mut buf = vec![0u8; 59];
    buf[..3].copy_from_slice(&[0x08, 0x3B, 0x01]);
    for (i, s) in slots.iter().enumerate() {
        let b = action_bytes(s.action).ok_or(format!("acción desconocida {}", s.action))?;
        let bytes = match s.action {
            KEY_COMBO if s.key == 0 && s.modifiers == 0 => return Err("hay una combinación de teclas sin teclas".into()),
            KEY_COMBO => [b[0], s.modifiers, s.key],
            MACRO => [b[0], 0, i as u8 + 1], // el firmware guarda la macro de cada botón en su ranura
            _ => b,
        };
        buf[3 + 3 * i..6 + 3 * i].copy_from_slice(&bytes);
    }
    (buf[57], buf[58]) = checksum(&buf, 3, 56);
    Ok(buf)
}

/// Eventos -> pares de bytes (FUN_00414700): [round(ms/10) | 0x01 pulsar / 0x81 soltar, código].
fn encode_macro_events(events: &[MacroEvent]) -> Result<Vec<[u8; 2]>, String> {
    let mut out = Vec::new();
    let mut longs = 0;
    for e in events {
        let delay = e.delay.max(1);
        let flag = if e.down { 0x01 } else { 0x81 };
        if delay <= MACRO_LONG_DELAY_MS {
            out.push([(((delay + 5) / 10) as u8) | flag, e.code]);
            continue;
        }
        if longs >= 10 {
            return Err("máximo 10 retardos de más de 1,27 s por macro".into());
        }
        let (q, r) = (delay / 200, (delay % 200).max(1));
        out.push([(((r + 5) / 10) as u8) | flag, e.code]);
        out.push([q as u8, 0x03]);
        longs += 1;
    }
    if out.len() > MACRO_MAX_PAIRS {
        return Err(format!("la macro es demasiado larga ({} de {MACRO_MAX_PAIRS} eventos)", out.len()));
    }
    Ok(out)
}

/// Report 0x09 lógico (131 bytes); se envía troceado con `macro_chunks`.
pub fn build_macro(slot_index: usize, events: &[MacroEvent], mode: u8, repeat: u32) -> Result<Vec<u8>, String> {
    if events.is_empty() {
        return Err("hay un botón con una macro vacía".into());
    }
    if mode > 2 {
        return Err("modo de macro inválido".into());
    }
    let pairs = encode_macro_events(events)?;
    let mut buf = vec![0u8; 131];
    buf[..3].copy_from_slice(&[0x09, 0x83, slot_index as u8 + 1]);
    buf[3] = mode;
    buf[7] = repeat.clamp(1, 255) as u8;
    buf[28] = pairs.len() as u8;
    for (i, p) in pairs.iter().enumerate() {
        buf[29 + 2 * i..31 + 2 * i].copy_from_slice(p);
    }
    (buf[129], buf[130]) = checksum(&buf, 3, 128);
    Ok(buf)
}

/// Trocea el report 0x09 en 3 envíos de 64 bytes (FUN_00413940).
pub fn macro_chunks(m: &[u8], wireless: bool) -> Vec<Vec<u8>> {
    let mut body = m[3..].to_vec();
    body.resize(180, 0);
    (0..3)
        .map(|k| {
            let len = if wireless && k == 2 { 0x0C } else { 0x40 }; // el receptor recibe el último trozo corto
            let mut c = vec![0x09, len, m[2], k as u8];
            c.extend_from_slice(&body[60 * k..60 * (k + 1)]);
            c
        })
        .collect()
}

/// Report de entrada 0x03 de la colección 0x0A: `[03, tipo_lo, tipo_hi, valor_lo, valor_hi]`.
pub fn parse_event(r: &[u8]) -> Option<(u16, u16)> {
    (r.len() >= 5 && r[0] == 0x03).then(|| (u16::from_le_bytes([r[1], r[2]]), u16::from_le_bytes([r[3], r[4]])))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_ACTIONS: [u8; 18] = [1, 2, 3, 6, 7, 8, 4, 5, 52, 0, 0, 0, 0, 0, 0, 0, 12, 11];

    fn slots() -> Vec<Slot> {
        DEFAULT_ACTIONS
            .iter()
            .map(|&a| Slot { action: a, modifiers: 0, key: 0, events: vec![], mode: 0, repeat: 1 })
            .collect()
    }

    fn ev(code: u8, down: bool, delay: u32) -> MacroEvent {
        MacroEvent { code, down, delay }
    }

    #[test]
    fn polling() {
        assert_eq!(build_polling(1000).unwrap(), [6, 9, 1, 1, 0xFE, 0, 0, 0, 0]);
        assert_eq!(build_polling(500).unwrap()[3..5], [2, 0xFD]); // confirmado en hardware
        assert!(build_polling(2000).is_err());
        assert_eq!(polling_hz(8), Some(125));
    }

    #[test]
    fn dpi_factory_values() {
        let p = Performance {
            dpi: vec![800, 1200, 1600, 3200, 5600, 26000],
            active: 2,
            colors: vec![[255, 0, 0]; 8],
            polling: 1000,
            ripple: false,
            angle_snap: false,
            motion_sync: true,
        };
        let r = build_dpi(&p).unwrap();
        assert_eq!(r.len(), 56);
        assert_eq!(r[..8], [4, 0x38, 1, 0, 0, 0x3F, 0, 1]);
        assert_eq!(r[8..14], [15, 23, 31, 63, 111, (519 & 0xFF) as u8]);
        assert_eq!(r[21], (519 >> 8) as u8);
        assert_eq!((r[24], r[49]), (2, 1));
        let sum = r[3..50].iter().map(|&b| b as u32).sum::<u32>() & 0xFFFF;
        assert_eq!(((r[50] as u32) << 8) | r[51] as u32, sum);
        for bad in [vec![], vec![75], vec![26050], (1..10).map(|i| i * 50).collect()] {
            assert!(build_dpi(&Performance { dpi: bad, active: 1, ..p.clone() }).is_err());
        }
    }

    #[test]
    fn buttons_factory_combo_macro() {
        let r = build_buttons(&slots()).unwrap();
        assert_eq!(r.len(), 59);
        assert_eq!(r[..6], [8, 0x3B, 1, 2, 0, 0]);
        assert_eq!(r[27..30], [60, 0, 0]); // ranura 8: función de fábrica 52
        let mut s = slots();
        s[6] = Slot { action: KEY_COMBO, modifiers: 1, key: 6, ..s[6].clone() };
        s[7] = Slot { action: MACRO, ..s[7].clone() };
        let r = build_buttons(&s).unwrap();
        assert_eq!(r[21..27], [0x11, 1, 6, 0x12, 0, 8]);
        let sum = r[3..57].iter().map(|&b| b as u32).sum::<u32>() & 0xFFFF;
        assert_eq!(((r[57] as u32) << 8) | r[58] as u32, sum);
        let none: Vec<Slot> = slots().into_iter().map(|x| Slot { action: 0, ..x }).collect();
        assert!(build_buttons(&none).is_err());
    }

    #[test]
    fn macro_layout_and_chunks() {
        // Igual que el report enviado y confirmado en hardware desde la versión Python
        let m = build_macro(6, &[ev(0x04, true, 50), ev(0x04, false, 2500)], 0, 3).unwrap();
        assert_eq!(m.len(), 131);
        assert_eq!(m[..4], [9, 0x83, 7, 0]);
        assert_eq!((m[7], m[28]), (3, 3));
        assert_eq!(m[29..35], [5 | 1, 0x04, 10 | 0x81, 0x04, 12, 0x03]);
        let wired = macro_chunks(&m, false);
        assert!(wired.iter().all(|c| c.len() == 64));
        assert_eq!(wired[0][..4], [9, 0x40, 7, 0]);
        assert_eq!(macro_chunks(&m, true)[2][..4], [9, 0x0C, 7, 2]);
        let joined: Vec<u8> = wired.iter().flat_map(|c| c[4..].to_vec()).collect();
        assert_eq!(joined[..128], m[3..131]);
        let long: Vec<MacroEvent> = (0..51).map(|i| ev(4, i % 2 == 0, 10)).collect();
        assert!(build_macro(0, &long, 0, 1).is_err());
    }

    #[test]
    fn events() {
        assert_eq!(parse_event(&[3, 0x10, 0x50, 0, 8]), Some((EV_ACK, 0x0800)));
        assert_eq!(parse_event(&[3, 0x10, 0x40, 1, 10]), Some((EV_STATUS, 0x0A01)));
        assert_eq!(parse_event(&[1, 0, 0, 0, 0]), None);
    }
}
