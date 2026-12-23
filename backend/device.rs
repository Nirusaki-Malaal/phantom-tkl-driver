extern crate hidapi;

use hidapi::{HidApi, HidDevice};

pub const VID: u16 = 0x320F;
pub const PID: u16 = 0x505B;
pub const INTERFACE: i32 = 1;
pub const USAGE_PAGE_MIN: u16 = 0xFF00;

pub struct Keyboard {
    dev: HidDevice,
}
impl Keyboard {
    pub fn open() -> Result<Self, String> {
        match HidApi::new() {
            Ok(api) => {
                let mut dev = None;
                for device in api.device_list() {
                    if device.vendor_id() == 0x320F
                        && device.product_id() == 0x505B
                        && device.usage_page() >= 0xFF00
                        && device.interface_number() == 1
                    {
                        dev = Some(device.open_device(&api).map_err(|e| e.to_string())?);
                    }
                }
                let dev = dev.ok_or("Device Not Found")?; // returns the err straight
                Ok(Self { dev })
            }
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn send_and_drain(&self, pkt: &[u8; 64]) -> Result<(), String> {
        self.dev.write(pkt).map_err(|e| e.to_string())?;
        let mut buf = [0u8; 64];
        while let Ok(n) = self.dev.read_timeout(&mut buf, 100) {
            if n == 0 {
                break;
            }
        }
        Ok(())
    }
}
