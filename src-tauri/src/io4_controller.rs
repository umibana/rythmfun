//! Independent IO4 reader; releases every handle while a game runs.
use std::{collections::VecDeque, sync::{mpsc, Arc, Mutex}, thread::{self, JoinHandle}, time::{Duration, Instant}};
use crate::{io4_hid::Io4Hid, io4_profile::{Navigation, ring_buttons}, controller_profile::Action};

#[derive(Default)]
pub struct State {
    pub connected: bool,
    /// Physical identity survives a deliberate pause until the next device probe.
    pub present: bool,
    pub raw: Vec<u8>,
    pub buttons: [bool; 8],
    pub status: String,
    pub actions: VecDeque<(Action, Instant)>,
}
impl State {
    fn reset(&mut self, status: impl Into<String>) {
        *self = Self { status: status.into(), ..Default::default() };
    }
}
enum Command { Pause(mpsc::Sender<()>), Resume, Stop }
pub struct Io4Controller {
    pub state: Arc<Mutex<State>>,
    commands: mpsc::Sender<Command>,
    worker: Option<JoinHandle<()>>,
}
impl Io4Controller {
    pub fn new() -> std::io::Result<Self> {
        let state = Arc::new(Mutex::new(State::default()));
        let (commands, receiver) = mpsc::channel();
        let shared = state.clone();
        let worker = thread::Builder::new().name("io4-input".into()).spawn(move || run(shared, receiver))?;
        Ok(Self { state, commands, worker: Some(worker) })
    }
    pub fn pause(&self) -> Result<(), String> {
        let (ack, receiver) = mpsc::channel();
        self.commands.send(Command::Pause(ack)).map_err(|_| "El lector IO4 no responde")?;
        if receiver.recv_timeout(Duration::from_secs(2)).is_err() {
            self.resume();
            return Err("No se pudo liberar IO4 para el juego".into());
        }
        Ok(())
    }
    pub fn resume(&self) { let _ = self.commands.send(Command::Resume); }
}
impl Drop for Io4Controller {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(worker) = self.worker.take() { let _ = worker.join(); }
    }
}
fn run(shared: Arc<Mutex<State>>, commands: mpsc::Receiver<Command>) {
    let mut device = None;
    let mut paused = false;
    let mut nav = Navigation::default();
    let mut retry = Instant::now();
    loop {
        let command = if paused || device.is_none() {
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
                device = None; // Close BEFORE acknowledgement.
                nav = Navigation::default();
                paused = true;
                let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                let present = state.present;
                state.reset("IO4 cedido al juego");
                state.present = present;
                let _ = ack.send(());
            }
            Some(Command::Resume) => { paused = false; retry = Instant::now(); nav = Navigation::default(); }
            None => {}
        }
        if paused { continue; }
        if device.is_none() && Instant::now() >= retry {
            retry = Instant::now() + Duration::from_secs(1);
            nav = Navigation::default();
            match Io4Hid::open() {
                Ok(Some(hid)) => {
                    device = Some(hid);
                    let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                    state.reset("Esperando entradas de NoronDX IO4…");
                    state.present = true;
                }
                Ok(None) => shared.lock().unwrap_or_else(|e| e.into_inner()).reset("NoronDX IO4 desconectado"),
                Err(e) => shared.lock().unwrap_or_else(|e| e.into_inner()).reset(format!("No se pudo abrir IO4: {e}")),
            }
        }
        let Some(hid) = device.as_ref() else { continue; };
        match hid.read() {
            Ok(Some(raw)) => {
                let buttons = ring_buttons(&raw);
                let action = nav.update(&raw);
                let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(buttons) = buttons {
                    state.connected = true;
                    state.buttons = buttons;
                    state.status = "NoronDX IO4 conectado".into();
                    if let Some(action) = action {
                        if state.actions.len() == 32 { state.actions.pop_front(); }
                        state.actions.push_back((action, Instant::now()));
                    }
                } else { state.reset("Formato IO4 no reconocido"); }
                state.present = true; // A report, even malformed, is evidence the physical device exists.
                state.raw = raw;
            }
            Ok(None) => {}
            Err(e) => {
                device = None;
                nav = Navigation::default();
                shared.lock().unwrap_or_else(|e| e.into_inner()).reset(format!("IO4 desconectado: {e}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_acknowledgement_clears_pending_buttons_and_stays_paused() {
        let reader = Io4Controller::new().unwrap();
        {
            let mut state = reader.state.lock().unwrap();
            state.connected = true;
            state.present = true;
            state.raw = vec![1; 64];
            state.buttons = [true; 8];
            state.actions.push_back((Action::Confirm, Instant::now()));
        }
        reader.pause().unwrap();
        thread::sleep(Duration::from_millis(150));
        let state = reader.state.lock().unwrap();
        assert!(!state.connected);
        assert!(state.present);
        assert!(state.actions.is_empty());
        assert!(state.raw.is_empty());
        assert_eq!(state.buttons, [false; 8]);
        assert_eq!(state.status, "IO4 cedido al juego");
    }
}
