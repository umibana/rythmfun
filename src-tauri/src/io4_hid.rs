//! Read-only IO4 HID transport. Never sends firmware/configuration commands.
use std::{ffi::c_void, ptr::null_mut};
use crate::controller_usb::io4_hid_paths;
type Handle = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Overlapped { internal: usize, internal_high: usize, offset: u32, offset_high: u32, event: Handle }

#[repr(C)]
#[derive(Default)]
struct HidCaps {
    usage: u16, usage_page: u16, input_length: u16, output_length: u16, feature_length: u16,
    reserved: [u16; 17], link_nodes: u16, input_buttons: u16, input_values: u16, input_indices: u16,
    output_buttons: u16, output_values: u16, output_indices: u16,
    feature_buttons: u16, feature_values: u16, feature_indices: u16,
}

#[link(name = "hid")]
extern "system" {
    fn HidD_GetPreparsedData(file: Handle, data: *mut Handle) -> u8;
    fn HidD_FreePreparsedData(data: Handle) -> u8;
    fn HidP_GetCaps(data: Handle, caps: *mut HidCaps) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(path: *const u16, access: u32, share: u32, security: Handle, disposition: u32, flags: u32, template: Handle) -> Handle;
    fn CreateEventW(security: Handle, manual: i32, initial: i32, name: *const u16) -> Handle;
    fn ResetEvent(event: Handle) -> i32;
    fn ReadFile(file: Handle, buffer: *mut u8, size: u32, done: *mut u32, overlapped: *mut Overlapped) -> i32;
    fn WaitForSingleObject(handle: Handle, timeout: u32) -> u32;
    fn CancelIoEx(file: Handle, overlapped: *mut Overlapped) -> i32;
    fn GetOverlappedResult(file: Handle, overlapped: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
}

pub struct Io4Hid { file: Handle, event: Handle, report_length: u16 }

impl Io4Hid {
    pub fn open() -> Result<Option<Self>, String> {
        Self::open_kind(false)
    }
    pub fn open_supernova() -> Result<Option<Self>, String> {
        Self::open_kind(true)
    }
    fn open_kind(supernova: bool) -> Result<Option<Self>, String> {
        let mut last_error = None;
        for path in io4_hid_paths(supernova)? {
            // Inspect top-level collection first; never open the keyboard interface for input.
            let file = unsafe { CreateFileW(path.as_ptr(), 0, 3, null_mut(), 3, 0, null_mut()) };
            if file as isize == -1 { last_error = Some(std::io::Error::last_os_error().to_string()); continue; }
            let mut data = null_mut();
            let mut caps = HidCaps::default();
            let valid = unsafe {
                let ok = HidD_GetPreparsedData(file, &mut data) != 0;
                let parsed = ok && HidP_GetCaps(data, &mut caps) >= 0;
                if ok { HidD_FreePreparsedData(data); }
                CloseHandle(file);
                parsed
            };
            if !valid || caps.usage_page != 1 || !matches!(caps.usage, 4 | 5)
                || !matches!(caps.input_length, 32 | 64) { continue; }
            let file = unsafe { CreateFileW(path.as_ptr(), 0x80000000, 3, null_mut(), 3, 0x40000000, null_mut()) };
            if file as isize == -1 { last_error = Some(std::io::Error::last_os_error().to_string()); continue; }
            let event = unsafe { CreateEventW(null_mut(), 1, 0, std::ptr::null()) };
            if event.is_null() {
                let error = std::io::Error::last_os_error().to_string();
                unsafe { CloseHandle(file); }
                last_error = Some(error);
                continue;
            }
            return Ok(Some(Self { file, event, report_length: caps.input_length }));
        }
        match last_error { Some(e) => Err(e), None => Ok(None) }
    }

    pub fn read(&self) -> Result<Option<Vec<u8>>, String> {
        let mut packet = vec![0; self.report_length as usize];
        let mut overlapped = Overlapped { event: self.event, ..Default::default() };
        let mut done = 0;
        unsafe { ResetEvent(self.event); }
        if unsafe { ReadFile(self.file, packet.as_mut_ptr(), packet.len() as u32, &mut done, &mut overlapped) } == 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(997) { return Err(error.to_string()); }
            let wait = unsafe { WaitForSingleObject(self.event, 100) };
            if wait != 0 {
                // Cancel AND drain before either the buffer or OVERLAPPED can leave scope.
                unsafe { CancelIoEx(self.file, &mut overlapped); GetOverlappedResult(self.file, &mut overlapped, &mut done, 1); }
                return if wait == 258 { Ok(None) } else { Err("Falló la espera IO4".into()) };
            }
            if unsafe { GetOverlappedResult(self.file, &mut overlapped, &mut done, 0) } == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        packet.truncate(done as usize);
        Ok(Some(packet))
    }
}

impl Drop for Io4Hid {
    fn drop(&mut self) { unsafe { CloseHandle(self.event); CloseHandle(self.file); } }
}
