//! Conexión con el X6: un hilo dedicado conecta, lee eventos (colección 0x0A) y envía reports (0x0B).
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use eframe::egui;
use hidapi::{HidApi, HidDevice};
use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_SetFeature;
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};

use crate::protocol::{self as p, macro_chunks, parse_event};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Status {
    pub connected: bool,
    pub model: String,
    pub vid: u16,
    pub pid: u16,
    pub link: String,
    pub battery: Option<u8>,
    pub charging: bool,
    pub asleep: bool,
    pub busy: bool,
}

pub enum UiEvent {
    Status(Status),
    Mice(Vec<crate::mice::Mouse>),
    DpiStage(u16),
    Polling(u32),
}

pub enum Job {
    Feature(Vec<u8>),
    Macro(Vec<u8>),
}

pub struct Command {
    pub jobs: Vec<Job>,
    pub reply: Sender<&'static str>, // "ok" (confirmado), "sent" (escrito sin ACK) o "fail"
}

struct Device {
    pid: u16,
    feat: HANDLE,
    ev: Option<HidDevice>,
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.feat) };
    }
}

impl Device {
    fn connect(api: &mut HidApi) -> Option<Device> {
        api.refresh_devices().ok()?;
        let infos: Vec<_> = api.device_list().filter(|d| d.vendor_id() == p::VID).collect();
        for pid in [p::PID_WIRED, p::PID_WIRELESS] {
            let Some(feat) = infos.iter().find(|d| d.product_id() == pid && d.usage_page() == 0x0B) else { continue };
            let path: Vec<u16> = feat.path().to_string_lossy().encode_utf16().chain([0]).collect();
            // HidD_SetFeature directo (como hiddriver.dll): acepta los reports cortos de cada ID
            let h = unsafe {
                CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                            std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
            };
            if h == INVALID_HANDLE_VALUE {
                continue;
            }
            let ev = infos
                .iter()
                .find(|d| d.product_id() == pid && d.usage_page() == 0x0A)
                .and_then(|d| d.open_device(api).ok());
            return Some(Device { pid, feat: h, ev });
        }
        None
    }

    fn wireless(&self) -> bool {
        self.pid == p::PID_WIRELESS
    }

    fn set_feature(&self, r: &[u8]) -> bool {
        unsafe { HidD_SetFeature(self.feat, r.as_ptr() as *const c_void, r.len() as u32) != 0 }
    }

    /// Ok(None) = sin evento en el plazo; Err = el dispositivo desapareció.
    fn read_event(&self, timeout_ms: i32) -> Result<Option<(u16, u16)>, ()> {
        let Some(d) = &self.ev else {
            std::thread::sleep(Duration::from_millis(timeout_ms as u64));
            return Ok(None);
        };
        let mut buf = [0u8; 64];
        match d.read_timeout(&mut buf, timeout_ms) {
            Ok(n) => Ok(parse_event(&buf[..n])),
            Err(_) => Err(()),
        }
    }
}

struct Worker {
    tx: Sender<UiEvent>,
    ctx: egui::Context,
    status: Status,
    sent: Status,
    last_beat: Instant,
    ack: Option<bool>,
}

impl Worker {
    fn emit(&self, e: UiEvent) {
        let _ = self.tx.send(e);
        self.ctx.request_repaint();
    }

    fn publish(&mut self) {
        if self.sent != self.status {
            self.sent = self.status.clone();
            self.emit(UiEvent::Status(self.status.clone()));
        }
    }

    fn on_event(&mut self, (kind, value): (u16, u16), wireless: bool) {
        let (lo, hi) = ((value & 0xFF) as u8, (value >> 8) as u8);
        match kind {
            p::EV_STATUS => {
                // latido cada ~4 s con batería (FUN_004135f0)
                self.last_beat = Instant::now();
                self.status.asleep = false;
                if wireless {
                    self.status.charging = lo == 3;
                    if !self.status.charging && (1..=10).contains(&hi) {
                        self.status.battery = Some(hi * 10);
                    }
                } else {
                    self.status.charging = lo != 2;
                    if !self.status.charging {
                        self.status.battery = Some(100);
                    }
                }
            }
            p::EV_BATTERY if (1..=10).contains(&value) => self.status.battery = Some(value as u8 * 10),
            p::EV_ACK => self.ack = Some(lo == 0), // valor = ID del report << 8
            p::EV_DPI_STAGE => self.emit(UiEvent::DpiStage(value)),
            p::EV_POLLING => {
                if let Some(hz) = p::polling_hz(value) {
                    self.emit(UiEvent::Polling(hz));
                }
            }
            _ => {}
        }
        self.publish();
    }

    /// Espera el ACK leyendo eventos (los demás eventos se siguen procesando).
    fn wait_ack(&mut self, d: &Device, timeout: Duration) -> Result<Option<bool>, ()> {
        let end = Instant::now() + timeout;
        while Instant::now() < end && self.ack.is_none() {
            let left = end.saturating_duration_since(Instant::now()).as_millis().max(1) as i32;
            if let Some(ev) = d.read_event(left.min(100))? {
                self.on_event(ev, d.wireless());
            }
        }
        Ok(self.ack.take())
    }

    // Medido en hardware: botones (0x08) y macros (0x09) reciben ACK 0x5010 (~0,4 s y ~2 s);
    // el polling no, así que en 2.4G se reenvía varias veces como hace X6.exe.
    fn send(&mut self, d: &Device, report: &[u8]) -> Result<&'static str, ()> {
        let tries = if d.wireless() { 3 } else { 1 };
        let mut written = false;
        for _ in 0..tries {
            self.ack = None;
            written |= d.set_feature(report);
            if let Some(ok) = self.wait_ack(d, Duration::from_millis(600))? {
                return Ok(if ok { "ok" } else { "fail" });
            }
        }
        Ok(if written { "sent" } else { "fail" })
    }

    fn send_macro(&mut self, d: &Device, m: &[u8]) -> Result<&'static str, ()> {
        let (tries, gap) = if d.wireless() { (2, 1000) } else { (1, 200) }; // el receptor necesita pausas
        let mut written = false;
        for _ in 0..tries {
            self.ack = None;
            let mut ok = true;
            for (k, chunk) in macro_chunks(m, d.wireless()).iter().enumerate() {
                ok &= d.set_feature(chunk);
                if k < 2 {
                    self.wait_ack(d, Duration::from_millis(gap))?; // pausa sin dejar de leer eventos
                }
            }
            written |= ok;
            // Medido: el ACK (valor 0x0900) llega ~2 s después del último trozo
            if let Some(acked) = self.wait_ack(d, Duration::from_millis(gap + 3000))? {
                return Ok(if acked { "ok" } else { "fail" });
            }
        }
        Ok(if written { "sent" } else { "fail" })
    }

    fn run_jobs(&mut self, d: &Device, jobs: &[Job]) -> Result<&'static str, ()> {
        let mut results = Vec::new();
        for job in jobs {
            results.push(match job {
                Job::Feature(r) => self.send(d, r)?,
                Job::Macro(m) => self.send_macro(d, m)?,
            });
        }
        Ok(if results.contains(&"fail") {
            "fail"
        } else if results.iter().all(|r| *r == "ok") {
            "ok"
        } else {
            "sent"
        })
    }
}

pub fn run(tx: Sender<UiEvent>, ctx: egui::Context, rx: Receiver<Command>) {
    let Ok(mut api) = HidApi::new() else { return };
    let mut w = Worker { tx, ctx, status: Status::default(), sent: Status::default(), last_beat: Instant::now(), ack: None };
    let mut dev: Option<Device> = None;
    let mut last_try = Instant::now() - Duration::from_secs(10);
    let (mut last_scan, mut mice) = (Instant::now() - Duration::from_secs(10), vec![]);
    loop {
        // Todos los mouse conectados, cada 2 s; solo se avisa a la interfaz si cambió la lista
        if last_scan.elapsed() >= Duration::from_secs(2) {
            last_scan = Instant::now();
            let now = crate::mice::scan(&mut api);
            if now != mice {
                mice = now;
                let _ = w.tx.send(UiEvent::Mice(mice.clone()));
                w.ctx.request_repaint();
            }
        }
        let Some(d) = dev.as_ref() else {
            if last_try.elapsed() >= Duration::from_secs(2) {
                last_try = Instant::now();
                if let Some(d) = Device::connect(&mut api) {
                    w.last_beat = Instant::now();
                    w.status = Status {
                        connected: true,
                        model: "Attack Shark X6".into(),
                        vid: p::VID,
                        pid: d.pid,
                        link: if d.wireless() { "Receptor 2.4G" } else { "Cable USB" }.into(),
                        ..Status::default()
                    };
                    dev = Some(d);
                    w.publish();
                    continue;
                }
            }
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(cmd) => drop(cmd.reply.send("fail")),
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            continue;
        };

        let mut lost = false;
        if let Ok(cmd) = rx.try_recv() {
            w.status.busy = true;
            w.publish();
            let result = w.run_jobs(d, &cmd.jobs);
            lost = result.is_err();
            let _ = cmd.reply.send(result.unwrap_or("fail"));
            w.ctx.request_repaint();
            w.status.busy = false;
        }
        if !lost {
            match d.read_event(100) {
                Ok(Some(ev)) => w.on_event(ev, d.wireless()),
                Ok(None) => {}
                Err(()) => lost = true,
            }
        }
        if lost {
            dev = None;
            w.status = Status::default();
        } else if d.wireless() && w.last_beat.elapsed() > Duration::from_secs(10) {
            w.status.asleep = true; // sin latido: dormido o fuera de alcance (watchdog de X6.exe)
        }
        w.publish();
    }
}
