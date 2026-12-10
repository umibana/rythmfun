//! Bounded slider access. Drops COM1 before a game is launched.
use std::{fs::{File, OpenOptions}, io::{Read, Write}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}};
use crate::supernova_protocol::{frame, Decoder};

#[repr(C)]
#[derive(Default)]
struct Timeouts { interval: u32, read_multiplier: u32, read_constant: u32, write_multiplier: u32, write_constant: u32 }
#[repr(C)]
#[derive(Default)]
struct Dcb { length: u32, baud: u32, flags: u32, reserved: u16, xon_limit: u16, xoff_limit: u16,
    byte_size: u8, parity: u8, stop: u8, xon: u8, xoff: u8, error: u8, eof: u8, event: u8, reserved1: u16 }
#[link(name="kernel32")]
extern "system" {
    fn SetCommTimeouts(file: *mut std::ffi::c_void, timeouts: *const Timeouts) -> i32;
    fn GetCommState(file: *mut std::ffi::c_void, dcb: *mut Dcb) -> i32;
    fn SetCommState(file: *mut std::ffi::c_void, dcb: *const Dcb) -> i32;
}
pub struct Slider { file: File, decoder: Decoder }
impl Slider {
    pub fn open() -> Result<Self, String> {
        // Open the enumerated Supernova interface, never an unrelated device
        // that happens to have COM1 assigned to it.
        let path = crate::controller_usb::supernova_slider_paths()?.into_iter().next()
            .ok_or("No se encontró el puerto del slider Supernova")?;
        let file = OpenOptions::new().read(true).write(true).share_mode(0).open(path)
            .map_err(|e| format!("Slider Supernova: {e}"))?;
        let handle = file.as_raw_handle();
        let mut dcb = Dcb { length: std::mem::size_of::<Dcb>() as u32, ..Default::default() };
        if unsafe { GetCommState(handle, &mut dcb) } == 0 { return Err(std::io::Error::last_os_error().to_string()); }
        dcb.baud = 115200; dcb.byte_size = 8; dcb.parity = 0; dcb.stop = 0; dcb.flags = 1;
        let timeouts = Timeouts { interval: u32::MAX, read_constant: 50, write_constant: 100, ..Default::default() };
        if unsafe { SetCommState(handle, &dcb) } == 0 || unsafe { SetCommTimeouts(handle, &timeouts) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut slider = Self { file, decoder: Decoder::default() };
        slider.send(4, &[])?; // stop a stream left behind by a previous host
        slider.send(3, &[])?;
        Ok(slider)
    }
    fn send(&mut self, command: u8, data: &[u8]) -> Result<(), String> {
        self.file.write_all(&frame(command, data)).map_err(|e| e.to_string())
    }
    pub fn read(&mut self) -> Result<Option<Vec<u8>>, String> {
        let mut bytes = [0;512];
        let count = self.file.read(&mut bytes).map_err(|e| e.to_string())?;
        Ok(self.decoder.feed(&bytes[..count]))
    }
    pub fn write_lights(&mut self, packet: &[u8;114]) -> Result<(), String> {
        let mut data = [0;97]; data[0] = 255;
        for pixel in 0..31 {
            let rgb = &packet[3+pixel*3..6+pixel*3];
            data[1+pixel*3..4+pixel*3].copy_from_slice(&[rgb[2],rgb[0],rgb[1]]);
        }
        self.send(2, &data)
    }
}
impl Drop for Slider {
    fn drop(&mut self) {
        let _ = self.write_lights(&[0;114]);
        let _ = self.send(4, &[]);
    }
}
