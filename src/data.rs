//! Datos de la interfaz y perfil (mismo JSON que la versión Python: se conservan perfil y macros).
use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui::Key;
use serde::{Deserialize, Serialize};

use crate::protocol::{MacroEvent, KEY_COMBO, MACRO};

pub const DPI_COLORS: [[u8; 3]; 8] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0],
    [0, 255, 255], [255, 0, 255], [255, 64, 0], [255, 255, 255]];
/// Asignación de fábrica de las 18 ranuras (DAT_0041d9d0 en X6.exe).
pub const DEFAULT_ACTIONS: [u8; 18] = [1, 2, 3, 6, 7, 8, 4, 5, 52, 0, 0, 0, 0, 0, 0, 0, 12, 11];
pub const MACRO_MODES: [&str; 3] = ["N veces", "Hasta volver a pulsar", "Mientras se mantiene"];
pub const MACRO_MAX_PAIRS: usize = 50;
pub const POLLING: [u32; 4] = [125, 250, 500, 1000];

pub fn slot_name(slot: usize) -> &'static str {
    match slot {
        0 => "Botón izquierdo", 1 => "Botón derecho", 2 => "Clic de rueda", 3 => "Botón DPI",
        4 => "Ranura 5", 5 => "Ranura 6", 6 => "Lateral adelante", 7 => "Lateral atrás",
        16 => "Rueda abajo", 17 => "Rueda arriba", _ => "Ranura",
    }
}

pub const ACTION_GROUPS: &[(&str, &[(u8, &str)])] = &[
    ("Mouse", &[(1, "Clic izquierdo"), (2, "Clic derecho"), (3, "Clic central"), (4, "Adelante"), (5, "Atrás"),
        (9, "Doble clic"), (10, "Fuego rápido"), (11, "Scroll arriba"), (12, "Scroll abajo"),
        (13, "Inclinar izquierda"), (14, "Inclinar derecha"), (22, "Easy aim"), (0, "Desactivado")]),
    ("DPI", &[(6, "Ciclo DPI"), (7, "DPI +"), (8, "DPI −"), (54, "Ciclo de perfil"),
        (55, "Perfil siguiente"), (56, "Perfil anterior")]),
    ("Macro", &[]), // la página lista las macros del perfil
    ("Teclas", &[(KEY_COMBO, "Combinación de teclas…"), (32, "Cortar"), (33, "Copiar"), (34, "Pegar"),
        (40, "Seleccionar todo"), (39, "Deshacer"), (38, "Rehacer"), (37, "Buscar"), (35, "Abrir"), (47, "Nuevo"),
        (36, "Guardar"), (41, "Imprimir"), (48, "Zoom +"), (49, "Zoom −")]),
    ("Media", &[(64, "Reproductor"), (65, "Reproducir / pausa"), (66, "Detener"), (67, "Pista anterior"),
        (68, "Pista siguiente"), (69, "Subir volumen"), (70, "Bajar volumen"), (71, "Silenciar")]),
    ("Windows", &[(42, "Cerrar ventana"), (43, "Cambiar ventana (Alt+Tab)"), (44, "Mostrar escritorio"),
        (45, "Ejecutar (Win+R)"), (46, "Bloquear PC"), (50, "Captura de pantalla")]),
    ("Web", &[(80, "Inicio"), (81, "Favoritos"), (82, "Adelante"), (83, "Atrás"), (84, "Detener"),
        (85, "Recargar"), (86, "Buscar"), (87, "Correo"), (88, "Calculadora"), (89, "Mi PC")]),
];

pub fn action_name(aid: u8) -> Option<&'static str> {
    ACTION_GROUPS.iter().flat_map(|(_, items)| items.iter()).find(|(a, _)| *a == aid).map(|(_, n)| *n)
}

pub fn key_name(usage: u8) -> String {
    let fixed = match usage {
        0x04..=0x1D => return ((b'A' + usage - 0x04) as char).to_string(),
        0x1E..=0x26 => return ((b'1' + usage - 0x1E) as char).to_string(),
        0x3A..=0x45 => return format!("F{}", usage - 0x39),
        0x59..=0x61 => return format!("Num {}", usage - 0x58),
        0x27 => "0", 0x28 => "Enter", 0x29 => "Esc", 0x2A => "Retroceso", 0x2B => "Tab", 0x2C => "Espacio",
        0x2D => "-", 0x2E => "=", 0x2F => "[", 0x30 => "]", 0x31 => "\\", 0x33 => ";", 0x34 => "'", 0x35 => "`",
        0x36 => ",", 0x37 => ".", 0x38 => "/", 0x39 => "Bloq Mayús", 0x46 => "Impr Pant", 0x47 => "Bloq Despl",
        0x48 => "Pausa", 0x49 => "Insert", 0x4A => "Inicio", 0x4B => "Re Pág", 0x4C => "Supr", 0x4D => "Fin",
        0x4E => "Av Pág", 0x4F => "→", 0x50 => "←", 0x51 => "↓", 0x52 => "↑", 0x53 => "Bloq Num",
        0x54 => "Num /", 0x55 => "Num *", 0x56 => "Num -", 0x57 => "Num +", 0x58 => "Num Enter", 0x62 => "Num 0",
        0x63 => "Num .", 0x64 => "<", 0x65 => "Menú", 0xE0 => "Ctrl izq", 0xE1 => "Shift izq", 0xE2 => "Alt izq",
        0xE3 => "Win izq", 0xE4 => "Ctrl der", 0xE5 => "Shift der", 0xE6 => "Alt der", 0xE7 => "Win der",
        0xF1 => "Clic izquierdo", 0xF2 => "Clic derecho", 0xF3 => "Clic central", 0xF4 => "Botón atrás",
        0xF5 => "Botón adelante",
        _ => return format!("0x{usage:02X}"),
    };
    fixed.to_string()
}

pub const MOUSE_CODES: [u8; 5] = [0xF1, 0xF2, 0xF3, 0xF4, 0xF5];
pub const MODS: [(u8, &str); 4] = [(1, "Ctrl"), (2, "Shift"), (4, "Alt"), (8, "Win")];

/// Tecla de egui -> HID Usage ID (página de teclado).
pub fn hid_of(key: Key) -> Option<u8> {
    use Key::*;
    let letters = [A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z];
    if let Some(i) = letters.iter().position(|k| *k == key) {
        return Some(0x04 + i as u8);
    }
    let digits = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0];
    if let Some(i) = digits.iter().position(|k| *k == key) {
        return Some(0x1E + i as u8);
    }
    let fkeys = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    if let Some(i) = fkeys.iter().position(|k| *k == key) {
        return Some(0x3A + i as u8);
    }
    Some(match key {
        Enter => 0x28, Escape => 0x29, Backspace => 0x2A, Tab => 0x2B, Space => 0x2C, Minus => 0x2D,
        Equals => 0x2E, OpenBracket => 0x2F, CloseBracket => 0x30, Backslash => 0x31, Semicolon => 0x33,
        Quote => 0x34, Backtick => 0x35, Comma => 0x36, Period => 0x37, Slash => 0x38, CapsLock => 0x39,
        PrintScreen => 0x46, ScrollLock => 0x47, Pause => 0x48, Insert => 0x49, Home => 0x4A, PageUp => 0x4B,
        Delete => 0x4C, End => 0x4D, PageDown => 0x4E, ArrowRight => 0x4F, ArrowLeft => 0x50,
        ArrowDown => 0x51, ArrowUp => 0x52, NumLock => 0x53, IntlBackslash => 0x64, Menu => 0x65,
        ControlLeft => 0xE0, ShiftLeft => 0xE1, AltLeft => 0xE2, SuperLeft => 0xE3,
        ControlRight => 0xE4, ShiftRight => 0xE5, AltRight => 0xE6, SuperRight => 0xE7,
        _ => return None,
    })
}

pub fn combo_name(modifiers: u8, key: u8) -> String {
    let mut parts: Vec<String> = MODS.iter().filter(|(b, _)| modifiers & b != 0).map(|(_, n)| n.to_string()).collect();
    if key != 0 {
        parts.push(key_name(key));
    }
    if parts.is_empty() { "—".into() } else { parts.join(" + ") }
}

/// Pares que ocupará la macro en el mouse (cada retardo > 1,27 s añade uno).
pub fn macro_pairs(events: &[MacroEvent]) -> usize {
    events.len() + events.iter().filter(|e| e.delay > 1270).count()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ButtonCfg {
    pub action: u8,
    #[serde(rename = "mod", default)]
    pub modifiers: u8,
    #[serde(default)]
    pub key: u8,
    #[serde(rename = "macro", default, skip_serializing_if = "Option::is_none")]
    pub macro_name: Option<String>,
    #[serde(default)]
    pub mode: u8,
    #[serde(default = "one")]
    pub repeat: u32,
}

fn one() -> u32 {
    1
}

impl ButtonCfg {
    pub fn action(action: u8) -> Self {
        Self { action, modifiers: 0, key: 0, macro_name: None, mode: 0, repeat: 1 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct MacroDef {
    #[serde(default)]
    pub events: Vec<MacroEvent>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub dpi: Vec<u32>,
    pub active: usize,
    /// El paquete de DPI los exige; el X6 no tiene RGB, así que no se editan.
    pub colors: Vec<[u8; 3]>,
    pub polling: u32,
    pub ripple: bool,
    pub angle_snap: bool,
    pub motion_sync: bool,
    pub buttons: Vec<ButtonCfg>,
    /// Capa de software (cualquier mouse): mismas ranuras que `buttons`; se usan 1, 2, 6, 7, 16 y 17.
    pub soft: Vec<ButtonCfg>,
    pub macros: BTreeMap<String, MacroDef>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Predeterminado".into(),
            dpi: vec![800, 1200, 1600, 3200, 5600, 26000], // valores de fábrica de X6.exe
            active: 2,
            colors: DPI_COLORS.to_vec(),
            polling: 1000,
            ripple: false,
            angle_snap: false,
            motion_sync: true,
            buttons: DEFAULT_ACTIONS.iter().map(|&a| ButtonCfg::action(a)).collect(),
            soft: DEFAULT_ACTIONS.iter().map(|&a| ButtonCfg::action(a)).collect(),
            macros: BTreeMap::new(),
        }
    }
}

impl Profile {
    pub fn slot_text(&self, s: &ButtonCfg) -> String {
        match s.action {
            KEY_COMBO => combo_name(s.modifiers, s.key),
            MACRO => match &s.macro_name {
                Some(n) if self.macros.contains_key(n) => format!("Macro: {n}"),
                _ => "Macro sin elegir".into(),
            },
            a => action_name(a).map(String::from).unwrap_or_else(|| format!("Función de fábrica ({a})")),
        }
    }

    pub fn path() -> PathBuf { data_dir().join("profile.json") }
    fn library() -> PathBuf { data_dir().join("profiles") }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| Self::from_json(&s).ok()).unwrap_or_default()
    }

    /// Lee y normaliza un perfil (archivo propio o importado: entrada no confiable).
    pub fn from_json(json: &str) -> Result<Self, String> {
        let mut p: Profile = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if p.buttons.len() != 18 {
            p.buttons = Profile::default().buttons;
        }
        if p.soft.len() != 18 {
            p.soft = Profile::default().soft;
        }
        p.colors.resize(8, [255, 255, 255]);
        if p.dpi.is_empty() || p.dpi.len() > 8 {
            p.dpi = Profile::default().dpi;
        }
        p.active = p.active.clamp(1, p.dpi.len());
        p.name = valid_name(&p.name).unwrap_or_else(|| "Predeterminado".into());
        Ok(p)
    }

    /// Guarda el perfil activo y su copia en la biblioteca.
    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&Self::path(), &json)?;
        write_atomic(&Self::library().join(format!("{}.json", self.name)), &json)
    }

    /// Perfiles guardados en la biblioteca, por nombre.
    pub fn saved() -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(Self::library()).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
            .filter(|n| valid_name(n).as_deref() == Some(n.as_str()))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    pub fn load_saved(name: &str) -> Result<Self, String> {
        let json = std::fs::read_to_string(Self::library().join(format!("{name}.json"))).map_err(|e| e.to_string())?;
        Ok(Profile { name: name.into(), ..Self::from_json(&json)? })
    }

    /// Guarda este perfil solo en la biblioteca (sin activarlo).
    pub fn store(&self) -> Result<(), String> {
        write_atomic(&Self::library().join(format!("{}.json", self.name)), &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?)
    }

    pub fn delete_saved(name: &str) -> Result<(), String> {
        std::fs::remove_file(Self::library().join(format!("{name}.json"))).map_err(|e| e.to_string())
    }

    /// Primer nombre libre a partir de `base` («Juego», «Juego 2», …).
    pub fn free_name(base: &str) -> String {
        let taken = Self::saved();
        let base: String = base.chars().take(28).collect();
        (1..).map(|i| if i == 1 { base.clone() } else { format!("{base} {i}") })
            .find(|n| !taken.iter().any(|t| t.to_lowercase() == n.to_lowercase())).unwrap()
    }
}

/// Lo último que aceptó el X6, para contar los cambios sin enviar (el mouse no deja leer su memoria).
/// None = nunca se ha enviado desde este PC.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Applied {
    pub perf: Option<Profile>,
    pub buttons: Option<Profile>,
}

impl Applied {
    fn path() -> PathBuf { data_dir().join("applied.json") }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write_atomic(&Self::path(), &serde_json::to_string(self).map_err(|e| e.to_string())?)
    }

    /// Ajustes de rendimiento distintos de los del mouse.
    pub fn perf_changes(&self, p: &Profile) -> Option<usize> {
        let o = self.perf.as_ref()?;
        let levels = o.dpi.len().abs_diff(p.dpi.len()) + o.dpi.iter().zip(&p.dpi).filter(|(a, b)| a != b).count();
        let rest = [o.active != p.active, o.polling != p.polling, o.ripple != p.ripple, o.angle_snap != p.angle_snap, o.motion_sync != p.motion_sync];
        Some(levels + rest.iter().filter(|c| **c).count())
    }

    /// El botón hace en el mouse algo distinto de lo que dice el perfil (el nombre de la macro no cuenta).
    pub fn button_changed(&self, p: &Profile, slot: usize) -> bool {
        fn sent(p: &Profile, slot: usize) -> Option<(ButtonCfg, Option<&MacroDef>)> {
            let b = p.buttons.get(slot)?;
            let m = b.macro_name.as_ref().filter(|_| b.action == MACRO).and_then(|n| p.macros.get(n));
            Some((ButtonCfg { macro_name: None, ..b.clone() }, m))
        }
        self.buttons.as_ref().is_some_and(|o| sent(o, slot) != sent(p, slot))
    }

    pub fn button_changes(&self, p: &Profile) -> Option<usize> {
        self.buttons.as_ref().map(|_| (0..p.buttons.len()).filter(|&i| self.button_changed(p, i)).count())
    }
}

/// Nombre de perfil usable como nombre de archivo en Windows, o None.
pub fn valid_name(raw: &str) -> Option<String> {
    let name = raw.trim();
    let upper = name.to_uppercase();
    let ok_char = |c: char| c.is_alphanumeric() || " -_()".contains(c);
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
        || (upper.len() == 4 && (upper.starts_with("COM") || upper.starts_with("LPT")) && upper.ends_with(|c: char| c.is_ascii_digit()));
    (!name.is_empty() && name.chars().count() <= 32 && name.chars().all(ok_char) && !reserved).then(|| name.to_string())
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("X6Control")
}

/// Escritura atómica: no se corrompe si se corta a mitad.
fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Preferencias de la aplicación (no del mouse).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub animations: bool,
    /// Cerrar la ventana la oculta en la bandeja y la capa de software sigue activa.
    pub tray: bool,
}

impl Default for Settings {
    fn default() -> Self { Self { animations: true, tray: true } }
}

impl Settings {
    fn path() -> PathBuf { data_dir().join("settings.json") }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        write_atomic(&Self::path(), &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_python_profile() {
        let json = r#"{"dpi":[800,1600],"active":2,"buttons":[{"action":1},{"action":16,"mod":1,"key":6},
            {"action":17,"macro":"Prueba hola","mode":0,"repeat":1}],"macros":{"Prueba hola":{"events":
            [{"code":11,"down":true,"delay":30}]}}}"#;
        let p: Profile = serde_json::from_str(json).unwrap();
        assert_eq!(p.buttons[1].modifiers, 1);
        assert_eq!(p.buttons[2].macro_name.as_deref(), Some("Prueba hola"));
        assert_eq!(p.slot_text(&p.buttons[1]), "Ctrl + C");
        assert_eq!(p.slot_text(&p.buttons[2]), "Macro: Prueba hola");
        assert_eq!(p.macros["Prueba hola"].events[0].code, 11);
    }

    #[test]
    fn counts_unsent_changes() {
        let mut p = Profile::default();
        assert_eq!((Applied::default().perf_changes(&p), Applied::default().button_changes(&p)), (None, None));
        p.macros.insert("a".into(), MacroDef { events: vec![MacroEvent { code: 4, down: true, delay: 10 }] });
        p.buttons[7] = ButtonCfg { macro_name: Some("a".into()), ..ButtonCfg::action(MACRO) };
        let sent = Applied { perf: Some(p.clone()), buttons: Some(p.clone()) };
        assert_eq!((sent.perf_changes(&p), sent.button_changes(&p)), (Some(0), Some(0)));
        p.dpi[0] = 400;
        p.dpi.pop();
        p.polling = 500;
        assert_eq!(sent.perf_changes(&p), Some(3));
        let def = p.macros.remove("a").unwrap();
        p.macros.insert("b".into(), def);
        p.buttons[7].macro_name = Some("b".into());
        assert_eq!(sent.button_changes(&p), Some(0), "renombrar la macro no cambia el mouse");
        p.macros.get_mut("b").unwrap().events[0].delay = 20;
        p.buttons[6] = ButtonCfg::action(33);
        assert_eq!(sent.button_changes(&p), Some(2));
    }

    #[test]
    fn profile_names() {
        assert_eq!(valid_name("  Juego FPS "), Some("Juego FPS".into()));
        for bad in ["", "a/b", "..", "con", "COM1", "x:y", "nombre*", &"x".repeat(33)] {
            assert_eq!(valid_name(bad), None, "{bad:?}");
        }
        assert_eq!(valid_name("Común 2"), Some("Común 2".into()));
        let p = Profile::from_json(r#"{"name":"../../evil","dpi":[]}"#).unwrap();
        assert_eq!(p.name, "Predeterminado");
        assert_eq!(p.dpi, Profile::default().dpi);
    }

    #[test]
    fn key_tables() {
        assert_eq!(hid_of(Key::A), Some(0x04));
        assert_eq!(hid_of(Key::Num0), Some(0x27));
        assert_eq!(key_name(0x16), "S");
        assert_eq!(combo_name(1 | 2, 0x16), "Ctrl + Shift + S");
    }
}
