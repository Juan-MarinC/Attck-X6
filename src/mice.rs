//! Detección de todos los mouse conectados (colección HID 0x01/0x02) y su identificación.
use hidapi::HidApi;

#[derive(Clone, PartialEq, Debug)]
pub struct Mouse {
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub vendor: String,
}

impl Mouse {
    /// Mouse con protocolo propio conocido: se configura en su memoria. El resto, por software.
    pub fn hardware(&self) -> bool {
        self.vid == crate::protocol::VID && [crate::protocol::PID_WIRED, crate::protocol::PID_WIRELESS].contains(&self.pid)
    }
}

/// Fabricantes frecuentes por VID, solo si el mouse no informa el suyo.
fn vendor_of(vid: u16) -> Option<&'static str> {
    Some(match vid {
        0x046D => "Logitech", 0x1532 => "Razer", 0x1038 => "SteelSeries", 0x1B1C => "Corsair", 0x045E => "Microsoft",
        0x0951 => "HyperX", 0x03F0 => "HP", 0x413C => "Dell", 0x17EF => "Lenovo", 0x093A => "PixArt",
        0x258A => "SinoWealth", 0x1D57 => "Xenta",
        _ => return None,
    })
}

/// Nombre a mostrar: el del catálogo de imágenes, si no el que informa el USB, si no fabricante e IDs.
pub fn identify(vid: u16, pid: u16, product: Option<&str>, maker: Option<&str>) -> Mouse {
    let clean = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let vendor = clean(maker).or_else(|| vendor_of(vid).map(String::from)).unwrap_or_else(|| "Fabricante desconocido".into());
    let name = crate::viewer::known_name(vid, pid).map(String::from)
        .or_else(|| clean(product))
        .unwrap_or_else(|| format!("Mouse {vid:04X}:{pid:04X}"));
    Mouse { vid, pid, name, vendor }
}

/// Un elemento por VID:PID (un receptor expone varias colecciones), ordenados por nombre.
pub fn scan(api: &mut HidApi) -> Vec<Mouse> {
    if api.refresh_devices().is_err() {
        return vec![];
    }
    let mut list: Vec<Mouse> = vec![];
    for d in api.device_list().filter(|d| d.usage_page() == 0x01 && d.usage() == 0x02 && d.vendor_id() != 0) {
        if !list.iter().any(|m| m.vid == d.vendor_id() && m.pid == d.product_id()) {
            list.push(identify(d.vendor_id(), d.product_id(), d.product_string(), d.manufacturer_string()));
        }
    }
    list.sort_by(|a, b| b.hardware().cmp(&a.hardware()).then(a.name.cmp(&b.name)));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_known_and_unknown() {
        let x6 = identify(0x1D57, 0xFA60, Some("2.4G Wireless Receiver"), None);
        assert_eq!(x6.name, "Attack Shark X6"); // el catálogo manda sobre el nombre USB genérico
        assert!(x6.hardware());
        let g = identify(0x046D, 0xC08B, Some(" G502 HERO Gaming Mouse "), None);
        assert_eq!((g.name.as_str(), g.vendor.as_str()), ("G502 HERO Gaming Mouse", "Logitech"));
        assert!(!g.hardware());
        let anon = identify(0x3151, 0x4005, Some(""), None);
        assert_eq!((anon.name.as_str(), anon.vendor.as_str()), ("Mouse 3151:4005", "Fabricante desconocido"));
    }
}
