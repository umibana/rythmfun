use crate::controller_profile::{tasoller_zones, tasoller_lights, hid_fn_buttons, Action, ZoneEdges, StopCombo, Fn1Tap};
use crate::controller_hid::TasollerHid;
use crate::controller_usb::TasollerUsb;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo { pub vendor_id: u16, pub product_id: u16, name: String }

#[derive(Serialize)]
pub struct Snapshot {
    device: Option<DeviceInfo>,
    pub devices: Vec<DeviceInfo>,
    reports: Vec<Report>,
    raw: Vec<u8>,
    actions: Vec<&'static str>,
    pub status: String,
}

#[derive(Serialize)]
struct Report { device: DeviceInfo, raw: Vec<u8> }

#[derive(Default)]
struct Shared {
    device: Option<DeviceInfo>,
    raw: Vec<u8>,
    actions: VecDeque<(Action, Instant)>,
    status: String,
}

impl Shared {
    fn reset(&mut self, status: impl Into<String>) {
        self.device = None;
        self.raw.clear();
        self.actions.clear();
        self.status = status.into();
    }
}

enum Command { Pause(mpsc::Sender<()>), Resume, Stop }

#[derive(Default)]
struct PhysicalPresence {
    checked: Option<Instant>,
    devices: Vec<DeviceInfo>,
    error: Option<String>,
}

pub struct Controller {
    io4: crate::io4_controller::Io4Controller,
    pub stop_requested: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
    commands: mpsc::Sender<Command>,
    worker: Mutex<Option<JoinHandle<()>>>,
    physical: Mutex<PhysicalPresence>,
    yuancon: Mutex<crate::yuancon::Navigation>,
}

impl Controller {
    pub fn new() -> std::io::Result<Self> {
        let io4 = crate::io4_controller::Io4Controller::new()?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (commands, receiver) = mpsc::channel();
        let state = shared.clone();
        let stop_requested = Arc::new(AtomicBool::new(false));
        let stop = stop_requested.clone();
        let worker = thread::Builder::new().name("controller-input".into()).spawn(move || run(state, receiver, stop))?;
        Ok(Self { io4, shared, commands, worker: Mutex::new(Some(worker)), physical: Mutex::new(PhysicalPresence::default()), yuancon: Mutex::new(Default::default()), stop_requested })
    }

    pub fn snapshot(&self) -> Snapshot {
        let (devices, error) = {
            let mut presence = self.physical.lock().unwrap_or_else(|e| e.into_inner());
            if presence.checked.is_none_or(|time| time.elapsed() >= Duration::from_millis(250)) {
                presence.checked = Some(Instant::now());
                match crate::controller_usb::connected_controllers() {
                    Ok(models) => {
                        presence.devices = models.into_iter().map(|(vendor_id, product_id)| DeviceInfo {
                            vendor_id, product_id,
                            name: if vendor_id == 0x0ca3 { "NoronDX IO4" } else { "TASOLLER PLUS" }.into(),
                        }).collect();
                        presence.error = None;
                    }
                    Err(error) => { presence.devices.clear(); presence.error = Some(error); }
                }
            }
            (presence.devices.clone(), presence.error.clone())
        };
        let mut snapshot = self.snapshot_for_presence(devices);
        if let Some((buttons, actions)) = self.yuancon.lock().unwrap_or_else(|e| e.into_inner()).poll() {
            let device = DeviceInfo { vendor_id: 0x1ccf, product_id: 0x101c, name: "Yuancon SDVX Lite".into() };
            snapshot.actions.extend(actions);
            snapshot.reports.push(Report { device: device.clone(), raw: buttons.to_le_bytes().to_vec() });
            if snapshot.device.is_none() { snapshot.device = Some(device.clone()); }
            snapshot.devices.push(device);
            snapshot.status = format!("Yuancon SDVX Lite conectado · {}", snapshot.status);
        }
        if let Some(error) = error { snapshot.status.push_str(&format!(" · Detección USB: {error}")); }
        snapshot
    }

    fn snapshot_for_presence(&self, devices: Vec<DeviceInfo>) -> Snapshot {
        let mut s = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let mut io4 = self.io4.state.lock().unwrap_or_else(|e| e.into_inner());
        let actions = s.actions.drain(..).chain(io4.actions.drain(..)).filter(|(_, time)| time.elapsed() < Duration::from_millis(250)).map(|(a, _)| match a {
            Action::Left => "left", Action::Right => "right", Action::Back => "back", Action::Confirm => "confirm",
        }).collect();
        let mut reports = Vec::new();
        if let Some(device) = devices.iter().find(|d| (d.vendor_id, d.product_id) == (0x0ca3, 0x0021)).cloned() {
            if io4.connected { reports.push(Report { device, raw: io4.raw.clone() }); }
        }
        if let Some(device) = &s.device {
            if devices.iter().any(|d| (d.vendor_id, d.product_id) == (device.vendor_id, device.product_id)) {
                reports.push(Report { device: device.clone(), raw: s.raw.clone() });
            }
        }
        let status = if io4.status.is_empty() { s.status.clone() }
            else if s.device.is_some() { format!("{} · {}", io4.status, s.status) }
            else { io4.status.clone() };
        Snapshot { device: devices.first().cloned(), devices, reports, raw: s.raw.clone(), actions, status }
    }

    /// Wait until the reader has closed its handles before letting a game start.
    pub fn suspend(&self) -> Result<Suspension<'_>, String> {
        self.io4.pause()?;
        let (ack, receiver) = mpsc::channel();
        if self.commands.send(Command::Pause(ack)).is_err() {
            self.io4.resume();
            return Err("El lector de controles no responde".into());
        }
        if receiver.recv_timeout(Duration::from_secs(2)).is_err() {
            let _ = self.commands.send(Command::Resume);
            self.io4.resume();
            return Err("No se pudo liberar el controlador para el juego".into());
        }
        self.yuancon.lock().unwrap_or_else(|e| e.into_inner()).pause();
        Ok(Suspension(self))
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(worker) = self.worker.get_mut().unwrap_or_else(|e| e.into_inner()).take() { let _ = worker.join(); }
    }
}

pub struct Suspension<'a>(&'a Controller);
impl Drop for Suspension<'_> {
    fn drop(&mut self) {
        self.0.yuancon.lock().unwrap_or_else(|e| e.into_inner()).resume();
        self.0.io4.resume();
        let _ = self.0.commands.send(Command::Resume);
    }
}

fn run(shared: Arc<Mutex<Shared>>, commands: mpsc::Receiver<Command>, stop_requested: Arc<AtomicBool>) {
    let mut device = None;
    let mut edges = ZoneEdges::default();
    let mut paused = false;
    let mut retry = Instant::now();
    let mut last_valid = Instant::now();
    let mut buttons = None;
    let mut combo = StopCombo::default();
    let mut fn1 = Fn1Tap::default();
    let mut last_lights = None;
    let mut led_retry = Instant::now();
    let mut led_error = None;
    loop {
        let command = if (paused && buttons.is_none()) || (!paused && device.is_none()) {
            match commands.recv_timeout(Duration::from_millis(100)) {
                Ok(c) => Some(c), Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match commands.try_recv() {
                Ok(c) => Some(c), Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        };
        match command {
            Some(Command::Stop) => break,
            Some(Command::Pause(ack)) => {
                device = None; // Drop and close handles BEFORE acknowledging.
                edges = ZoneEdges::default();
                paused = true;
                retry = Instant::now();
                combo = StopCombo::default();
                fn1 = Fn1Tap::default();
                stop_requested.store(false, Ordering::SeqCst);
                shared.lock().unwrap_or_else(|e| e.into_inner()).reset("Controlador cedido al juego");
                let _ = ack.send(());
            }
            Some(Command::Resume) => {
                buttons = None;
                paused = false;
                retry = Instant::now();
                edges = ZoneEdges::default();
            }
            None => {}
        }
        if paused {
            if buttons.is_none() && Instant::now() >= retry {
                retry = Instant::now() + Duration::from_secs(1);
                match TasollerHid::open() {
                    Ok(Some(hid)) => { buttons = Some(hid); combo = StopCombo::default(); fn1 = Fn1Tap::default(); last_valid = Instant::now(); }
                    Ok(None) => shared.lock().unwrap_or_else(|e| e.into_inner()).status = "Juego activo · TASOLLER desconectado".into(),
                    Err(e) => shared.lock().unwrap_or_else(|e| e.into_inner()).status = format!("Juego activo · no se puede leer FN1 + FN2: {e}"),
                }
            }
            if let Some(hid) = buttons.as_ref() {
                match hid.read() {
                    Ok(Some(packet)) => {
                        if let Some(fn_buttons) = hid_fn_buttons(&packet) {
                            last_valid = Instant::now();
                            if combo.update(fn_buttons) { stop_requested.store(true, Ordering::SeqCst); }
                            if fn1.update(fn_buttons) { crate::win::request_track_skip(); }
                            shared.lock().unwrap_or_else(|e| e.into_inner()).status = "Juego activo · FN1 + FN2 para cerrar".into();
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        buttons = None;
                        combo = StopCombo::default();
                        fn1 = Fn1Tap::default();
                        shared.lock().unwrap_or_else(|e| e.into_inner()).status = format!("Lectura FN desconectada: {e}");
                    }
                }
            }
            if buttons.is_some() && last_valid.elapsed() > Duration::from_secs(1) {
                buttons = None;
                combo = StopCombo::default();
                fn1 = Fn1Tap::default();
            }
            continue;
        }
        if device.is_none() {
            if Instant::now() < retry { continue; }
            retry = Instant::now() + Duration::from_secs(1);
            match TasollerUsb::open() {
                Ok(Some(usb)) => {
                    device = Some(usb);
                    last_lights = None;
                    led_error = None;
                    led_retry = Instant::now();
                    edges = ZoneEdges::default();
                    last_valid = Instant::now();
                    shared.lock().unwrap_or_else(|e| e.into_inner()).reset("Esperando entradas de TASOLLER PLUS…");
                }
                Ok(None) => shared.lock().unwrap_or_else(|e| e.into_inner()).reset("Ningún TASOLLER PLUS conectado"),
                Err(e) => shared.lock().unwrap_or_else(|e| e.into_inner()).reset(format!("No se pudo abrir TASOLLER PLUS: {e}")),
            }
        }
        let Some(usb) = device.as_mut() else { continue; };
        match usb.read() {
            Ok(Some(packet)) => {
                if let Some(zones) = tasoller_zones(&packet) {
                    last_valid = Instant::now();
                    let lights = tasoller_lights(zones);
                    if last_lights != Some(lights) && Instant::now() >= led_retry {
                        match usb.write_lights(&lights) {
                            Ok(()) => { last_lights = Some(lights); led_error = None; }
                            Err(e) => { led_error = Some(e); led_retry = Instant::now() + Duration::from_secs(1); }
                        }
                    }
                    let action = edges.update(zones);
                    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if s.device.is_none() { s.device = Some(DeviceInfo { vendor_id: 0x0e8f, product_id: 0x1231, name: "TASOLLER PLUS".into() }); }
                    s.raw = packet;
                    s.status = "Conectado · izquierda | derecha | volver | confirmar".into();
                    if let Some(e) = &led_error { s.status.push_str(&format!(" · LED: {e}")); }
                    if let Some(action) = action {
                        if s.actions.len() == 32 { s.actions.pop_front(); }
                        s.actions.push_back((action, Instant::now()));
                    }
                } else {
                    edges = ZoneEdges::default();
                    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                    s.reset("Formato de entrada TASOLLER PLUS no reconocido");
                    s.raw = packet;
                }
            }
            Ok(None) => {}
            Err(e) => {
                device = None;
                edges = ZoneEdges::default();
                shared.lock().unwrap_or_else(|e| e.into_inner()).reset(format!("TASOLLER PLUS desconectado: {e}"));
            }
        }
        if device.is_some() && last_valid.elapsed() > Duration::from_secs(1) {
            device = None;
            edges = ZoneEdges::default();
            shared.lock().unwrap_or_else(|e| e.into_inner()).reset("TASOLLER PLUS no entrega entradas válidas");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_drains_actions_and_discards_old_input() {
        let mut shared = Shared::default();
        shared.actions.push_back((Action::Confirm, Instant::now() - Duration::from_secs(1)));
        shared.actions.push_back((Action::Left, Instant::now()));
        let (commands, _receiver) = mpsc::channel();
        let controller = Controller {
            io4: crate::io4_controller::Io4Controller::new().unwrap(),
            shared: Arc::new(Mutex::new(shared)), commands, worker: Mutex::new(None),
            physical: Mutex::new(PhysicalPresence::default()),
            yuancon: Mutex::new(Default::default()),
            stop_requested: Arc::new(AtomicBool::new(false)),
        };
        assert_eq!(controller.snapshot().actions, vec!["left"]);
        assert!(controller.snapshot().actions.is_empty());
    }

    #[test]
    fn disconnect_or_pause_clears_input_and_identity() {
        let mut shared = Shared::default();
        shared.device = Some(DeviceInfo { vendor_id: 0x0e8f, product_id: 0x1231, name: "TASOLLER PLUS".into() });
        shared.raw = vec![1; 36];
        shared.actions.push_back((Action::Confirm, Instant::now()));
        shared.reset("Desconectado");
        assert!(shared.device.is_none());
        assert!(shared.raw.is_empty());
        assert!(shared.actions.is_empty());
        assert_eq!(shared.status, "Desconectado");
    }

    #[test]
    fn physical_identity_survives_pause_but_disconnected_io4_does_not_mask_tasoller() {
        let (commands, _receiver) = mpsc::channel();
        let controller = Controller {
            io4: crate::io4_controller::Io4Controller::new().unwrap(),
            shared: Arc::new(Mutex::new(Shared::default())), commands, worker: Mutex::new(None),
            physical: Mutex::new(PhysicalPresence::default()),
            yuancon: Mutex::new(Default::default()),
            stop_requested: Arc::new(AtomicBool::new(false)),
        };
        controller.io4.pause().unwrap();
        {
            let mut state = controller.io4.state.lock().unwrap();
            state.present = true;
            state.connected = false;
        }
        let snapshot = controller.snapshot_for_presence(vec![DeviceInfo {vendor_id:0x0ca3,product_id:0x21,name:"NDX".into()}]);
        assert!(snapshot.devices.iter().any(|d| d.vendor_id == 0x0ca3 && d.product_id == 0x21));
        assert!(!snapshot.reports.iter().any(|r| r.device.vendor_id == 0x0ca3));
        let snapshot = controller.snapshot_for_presence(vec![DeviceInfo {vendor_id:0x0e8f,product_id:0x1231,name:"TASOLLER".into()}]);
        assert_eq!(snapshot.devices.len(),1);
        assert_eq!(snapshot.devices[0].vendor_id,0x0e8f,"physical TASOLLER must replace cached NDX identity during a game");
        assert!(!snapshot.reports.iter().any(|r| r.device.vendor_id==0x0ca3));
    }
}
