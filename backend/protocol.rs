use serde::{Deserialize, Serialize};

pub const REPORT_ID: u8 = 0x04;
pub const CMD_BEGIN: u8 = 0x01;
pub const CMD_COMMIT: u8 = 0x02;
pub const CMD_GET_EFFECT: u8 = 0x05;
pub const CMD_GET_KEYMAP: u8 = 0x07;
pub const CMD_GET_PER_KEY: u8 = 0x0a;
pub const CMD_GET_LED_MAP: u8 = 0x1b;
pub const CMD_SET_EFFECT: u8 = 0x06;
pub const CMD_SET_PER_KEY: u8 = 0x0b;

pub const EFFECT_LEN: u8 = 0x1a;
pub const TRANSACTION_LEN: u8 = 0x00;
pub const LED_MAP_CHUNKS: [(u8, u16); 3] = [(0x38, 0x00), (0x38, 0x38), (0x10, 0x70)];
pub const PER_KEY_CHUNKS: [(u8, u16); 7] = [
    (0x38, 0x000),
    (0x38, 0x038),
    (0x38, 0x070),
    (0x38, 0x0a8),
    (0x38, 0x0e0),
    (0x38, 0x118),
    (0x30, 0x150),
];

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    Corrugated = 1,
    Cloud = 2,
    Serpentine = 3,
    Spectrum = 4,
    Breathing = 5,
    Static = 6,
    Reactive = 7,
    Ripples = 8,
    Traverse = 9,
    Stars = 10,
    Flowers = 11,
    Roll = 12,
    Wave = 13,
    Cartoon = 14,
    Rain = 15,
    Scan = 16,
    Surmount = 17,
    Speed = 18,
    Custom = 20,
}

impl TryFrom<u8> for Effect {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Effect::Corrugated),
            2 => Ok(Effect::Cloud),
            3 => Ok(Effect::Serpentine),
            4 => Ok(Effect::Spectrum),
            5 => Ok(Effect::Breathing),
            6 => Ok(Effect::Static),
            7 => Ok(Effect::Reactive),
            8 => Ok(Effect::Ripples),
            9 => Ok(Effect::Traverse),
            10 => Ok(Effect::Stars),
            11 => Ok(Effect::Flowers),
            12 => Ok(Effect::Roll),
            13 => Ok(Effect::Wave),
            14 => Ok(Effect::Cartoon),
            15 => Ok(Effect::Rain),
            16 => Ok(Effect::Scan),
            17 => Ok(Effect::Surmount),
            18 => Ok(Effect::Speed),
            20 => Ok(Effect::Custom),
            _ => Err(format!("Invalid Effect value: {value}")),
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PollingRate {
    #[default]
    Hz1000 = 0,
    Hz500 = 1,
    Hz250 = 2,
    Hz125 = 3,
}

impl TryFrom<u8> for PollingRate {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(PollingRate::Hz1000),
            1 => Ok(PollingRate::Hz500),
            2 => Ok(PollingRate::Hz250),
            3 => Ok(PollingRate::Hz125),
            _ => Err(format!("Invalid Polling Rate: {value}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectConfig {
    pub effect: Effect,
    pub bright: u8,
    pub speed: u8,
    pub direction: bool,
    pub rainbow: bool,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub group: u8,
    pub anti_ghosting: bool,
    pub super_lock: bool,
    pub wasd_swap: bool, // Swap the WASD keys with Arrow Keys
    pub polling_rate: PollingRate,
    pub custom_slot: u8, // For Custom RGB Mapping
}

impl Default for EffectConfig {
    // sets the default parameters to the struct
    fn default() -> Self {
        Self {
            effect: Effect::Static,
            bright: 4,
            speed: 2,
            direction: false,
            rainbow: false,
            r: 255,
            g: 255,
            b: 255,
            group: 0,
            anti_ghosting: true,
            super_lock: false,
            wasd_swap: false,
            polling_rate: PollingRate::default(),
            custom_slot: 0,
        }
    }
}

impl EffectConfig {
    pub fn begin_transaction() -> [u8; 64] {
        let mut payload: [u8; 64] = [0; 64];
        payload[0] = REPORT_ID; // HID Report ID
        payload[3] = CMD_BEGIN; // CMD
        payload[4] = TRANSACTION_LEN;
        let checksum: [u8; 2] = Self::get_checksum(&payload).to_le_bytes();
        payload[1..3].copy_from_slice(&checksum); // appending checksum
        payload
    }

    pub fn end_transaction() -> [u8; 64] {
        let mut payload: [u8; 64] = [0; 64];
        payload[0] = REPORT_ID; // HID Report ID
        payload[3] = CMD_COMMIT; // CMD
        payload[4] = TRANSACTION_LEN;
        let checksum: [u8; 2] = Self::get_checksum(&payload).to_le_bytes();
        payload[1..3].copy_from_slice(&checksum); // appending checksum
        payload
    }

    pub fn build_set_effect(&self) -> [u8; 64] {
        let mut payload: [u8; 64] = [0; 64];
        payload[0] = REPORT_ID; // HID Report ID
        payload[3] = CMD_SET_EFFECT; // CMD
        payload[4] = EFFECT_LEN; // length 26-bytes
        payload[9] = self.effect as u8;
        payload[10] = self.bright;
        payload[11] = self.speed;
        payload[12] = self.direction as u8;
        payload[13] = self.rainbow as u8;
        payload[14] = self.r;
        payload[15] = self.g;
        payload[16] = self.b;
        payload[26] = self.group;
        payload[27] = self.wasd_swap as u8;
        payload[28] = self.anti_ghosting as u8;
        payload[29] = self.super_lock as u8;
        payload[30] = self.polling_rate as u8;
        payload[33] = self.custom_slot;

        let checksum: [u8; 2] = Self::get_checksum(&payload).to_le_bytes();
        payload[1..3].copy_from_slice(&checksum); // appending checksum
        payload
    }

    pub fn build_get_effect() -> [u8; 64] {
        let mut payload: [u8; 64] = [0; 64];
        payload[0] = REPORT_ID; // Report ID
        payload[1..3].copy_from_slice(&[0x1f, 0x00]); // Checksum (its fixed so i did a precomputation here)
        payload[3] = CMD_GET_EFFECT; // Command
        payload[4] = EFFECT_LEN; // Length
        payload
    }

    pub fn parse_get_effect(resp: &[u8; 64]) -> Result<Self, String> {
        if resp[0] != REPORT_ID
            || resp[3] != CMD_GET_EFFECT
            || resp[4] != EFFECT_LEN
            || resp[7] != 0x00
        {
            return Err("Invalid GET_EFFECT Response Header".into());
        }
        Ok(Self {
            effect: Effect::try_from(resp[9])?,
            bright: resp[10],
            speed: resp[11],
            direction: resp[12] != 0,
            rainbow: resp[13] != 0,
            r: resp[14],
            g: resp[15],
            b: resp[16],
            group: resp[26],
            wasd_swap: resp[27] != 0,
            anti_ghosting: resp[28] != 0,
            super_lock: resp[29] != 0,
            polling_rate: PollingRate::try_from(resp[30])?,
            custom_slot: resp[33],
        })
    }

    pub fn build_led_map_chunks() -> [[u8; 64]; 3] {
        let mut packets = [[0u8; 64]; 3];
        for (i, (len, chunk_offset)) in LED_MAP_CHUNKS.iter().enumerate() {
            let payload = &mut packets[i];
            payload[0] = REPORT_ID;
            payload[3] = CMD_GET_LED_MAP;
            payload[4] = *len;
            payload[5..7].copy_from_slice(&chunk_offset.to_le_bytes());
            let checksum = Self::get_checksum(payload).to_le_bytes();
            payload[1..3].copy_from_slice(&checksum);
        }
        packets
    }

    pub fn build_keymap_chunks() -> [[u8; 64]; 7] {
        let mut packets = [[0u8; 64]; 7];
        for (i, (len, chunk_offset)) in PER_KEY_CHUNKS.iter().enumerate() {
            let payload = &mut packets[i];
            payload[0] = REPORT_ID;
            payload[3] = CMD_GET_KEYMAP;
            payload[4] = *len;
            payload[5..7].copy_from_slice(&chunk_offset.to_le_bytes());
            let checksum = Self::get_checksum(payload).to_le_bytes();
            payload[1..3].copy_from_slice(&checksum);
        }
        packets
    }

    pub fn build_get_custom_colors(slot: u8) -> Result<[[u8; 64]; 7], String> {
        if slot >= 10 {
            return Err(format!("Invalid Slot {slot}"));
        }
        let base_address = (slot as u16) * 512; // starting memory address for the memory profile (slot here)
        let mut packets = [[0u8; 64]; 7];
        for (i, (len, chunk_offset)) in PER_KEY_CHUNKS.iter().enumerate() {
            let addr = base_address + chunk_offset; // all slots are placed in memory at some offsets
            let payload = &mut packets[i];
            payload[0] = REPORT_ID;
            payload[3] = CMD_GET_PER_KEY;
            payload[4] = *len;
            payload[5..7].copy_from_slice(&addr.to_le_bytes());
            let checksum = Self::get_checksum(payload).to_le_bytes();
            payload[1..3].copy_from_slice(&checksum);
        }
        Ok(packets)
    }

    pub fn build_set_custom_colors(slot: u8, rgb: &[u8; 384]) -> Result<[[u8; 64]; 7], String> {
        if slot >= 10 {
            return Err(format!("Invalid Slot {slot}"));
        }
        let base_address = (slot as u16) * 512; // starting memory address for the memory profile (slot here)
        let mut packets = [[0u8; 64]; 7];
        for (i, (len, chunk_offset)) in PER_KEY_CHUNKS.iter().enumerate() {
            let addr = base_address + chunk_offset;
            let (start, count) = (*chunk_offset as usize, *len as usize);
            let payload = &mut packets[i];
            payload[0] = REPORT_ID;
            payload[3] = CMD_SET_PER_KEY;
            payload[4] = *len;
            payload[5..7].copy_from_slice(&addr.to_le_bytes());
            payload[8..8 + count].copy_from_slice(&rgb[start..start + count]);
            let checksum = Self::get_checksum(payload).to_le_bytes();
            payload[1..3].copy_from_slice(&checksum);
        }
        Ok(packets)
    }

    pub fn get_checksum(payload: &[u8; 64]) -> u16 {
        let mut checksum: u16 = 0;
        for i in 3..64 {
            checksum += u16::from(payload[i]);
        }
        checksum
    }
}
