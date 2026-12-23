extern crate hidapi;

use crate::protocol::{
    CMD_GET_EFFECT, EFFECT_LEN, EffectConfig, LED_MAP_CHUNKS, PER_KEY_CHUNKS,
};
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
        let mut buffer = [0u8; 64];
        while let Ok(n) = self.dev.read_timeout(&mut buffer, 100) {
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

        let mut buffer = [0u8; 64];
        while let Ok(n) = self.dev.read_timeout(&mut buffer, 100) {
            if n == 0 {
                break;
            }
            if buffer[3..5] == [CMD_GET_EFFECT, EFFECT_LEN] {
                return EffectConfig::parse_get_effect(&buffer);
            }
        }
        Err("No GET_EFFECT response".to_string())
    }

    pub fn read_led_map(&self) -> Result<[u8; 128], String> {
        let mut output = [0u8; 128];
        let packets = EffectConfig::build_led_map_chunks();
        for (i, payload) in packets.iter().enumerate() {
            self.dev.write(payload).map_err(|e| e.to_string())?;

            let (len, chunk_offset) = LED_MAP_CHUNKS[i];
            let mut buffer = [0u8; 64];
            while let Ok(n) = self.dev.read_timeout(&mut buffer, 100) {
                if n == 0 {
                    return Err("No GET_LED_MAP response".to_string());
                }
                // buffer[7] == 0x00 confirms device status OK (no error)
                if buffer[3..7] == payload[3..7] && buffer[7] == 0x00 {
                    let (start, count) = (chunk_offset as usize, len as usize);
                    output[start..(start + count)].copy_from_slice(&buffer[8..(8 + count)]);
                    break;
                }
            }
        }
        Ok(output)
    }

    pub fn read_keymap(&self) -> Result<[u8; 384], String> {
        let mut output = [0u8; 384];
        let packets = EffectConfig::build_keymap_chunks();
        self.send_and_drain(&EffectConfig::begin_transaction())?;
        for (i, payload) in packets.iter().enumerate() {
            self.dev.write(payload).map_err(|e| e.to_string())?;

            let (len, chunk_offset) = PER_KEY_CHUNKS[i];
            let mut buffer = [0u8; 64];
            while let Ok(n) = self.dev.read_timeout(&mut buffer, 100) {
                if n == 0 {
                    return Err("No GET_KEYMAP response".to_string());
                }
                // buffer[7] == 0x00 confirms device status OK (no error)
                if buffer[3..7] == payload[3..7] && buffer[7] == 0x00 {
                    let (start, count) = (chunk_offset as usize, len as usize);
                    output[start..start + count].copy_from_slice(&buffer[8..8 + count]);
                    break;
                }
            }
        }
        self.send_and_drain(&EffectConfig::end_transaction())?;
        Ok(output)
    }

    pub fn get_custom_colors(&self, slot: u8) -> Result<[u8; 384], String> {
        let mut output = [0u8; 384];
        let packets = EffectConfig::build_get_custom_colors(slot)?;
        self.send_and_drain(&EffectConfig::begin_transaction())?;
        for (i, payload) in packets.iter().enumerate() {
            self.dev.write(payload).map_err(|e| e.to_string())?;

            let (len, chunk_offset) = PER_KEY_CHUNKS[i];
            let mut buffer = [0u8; 64];
            while let Ok(n) = self.dev.read_timeout(&mut buffer, 100) {
                if n == 0 {
                    return Err("No GET_PER_KEY response".to_string());
                }
                // buffer[7] == 0x00 confirms device status OK (no error)
                if buffer[3..7] == payload[3..7] && buffer[7] == 0x00 {
                    let (start, count) = (chunk_offset as usize, len as usize);
                    output[start..start + count].copy_from_slice(&buffer[8..8 + count]);
                    break;
                }
            }
        }
        self.send_and_drain(&EffectConfig::end_transaction())?;
        Ok(output)
    }

    pub fn set_custom_colors(&self, slot: u8, rgb: &[u8; 384]) -> Result<(), String> {
        let packets = EffectConfig::build_set_custom_colors(slot, rgb)?;
        self.send_and_drain(&EffectConfig::begin_transaction())?;
        for payload in &packets {
            self.send_and_drain(payload)?;
        }
        self.send_and_drain(&EffectConfig::end_transaction())?;
        Ok(())
    }
}
