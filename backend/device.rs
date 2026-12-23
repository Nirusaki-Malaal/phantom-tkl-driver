extern crate hidapi;

use crate::protocol::{CMD_GET_EFFECT, EFFECT_LEN, EffectConfig};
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
                    if device.vendor_id() == VID
                        && device.product_id() == PID
                        && device.usage_page() >= USAGE_PAGE_MIN
                        && device.interface_number() == INTERFACE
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
    pub fn apply(&self, cfg: &EffectConfig) -> Result<(), String> {
        let pl1 = EffectConfig::begin_transaction();
        self.send_and_drain(&pl1)?;

        let pl2 = EffectConfig::build_set_effect(cfg);
        self.send_and_drain(&pl2)?;

        let pl3 = EffectConfig::end_transaction();
        self.send_and_drain(&pl3)?;

        Ok(())
    }

    pub fn read_state(&self) -> Result<EffectConfig, String> {
        self.dev
            .write(&EffectConfig::build_get_effect())
            .map_err(|e| e.to_string())?;

        let mut buf = [0u8; 64];
        while let Ok(n) = self.dev.read_timeout(&mut buf, 100) {
            if n == 0 {
                break;
            }
            if buf[3..5] == [CMD_GET_EFFECT, EFFECT_LEN] {
                return EffectConfig::parse_get_effect(&buf);
            }
        }
        Err("No GET_EFFECT response".to_string())
    }
}
