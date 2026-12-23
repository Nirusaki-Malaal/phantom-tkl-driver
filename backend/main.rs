extern crate hidapi;

use hidapi::HidApi;

fn begin_transcation() -> [u8; 64] {
    let mut payload: [u8; 64] = [0; 64];
    payload[0] = 0x04; // HID Report ID
    payload[3] = 0x01; // CMD
    payload[4] = 0x00; // length 26-bytes
    let checksum: [u8; 2] = calculate_checksum(&mut payload).to_le_bytes();
    payload[1..3].copy_from_slice(&checksum); // appending checksum
    payload
}

fn get_effect() -> [u8; 64] {
    let mut payload: [u8; 64] = [0; 64];
    payload[0] = 0x04;
    payload[3] = 0x05;
    payload[4] = 0x1a;

    let checksum: [u8; 2] = calculate_checksum(&mut payload).to_le_bytes();
    payload[1..3].copy_from_slice(&checksum); // appending checksum
    payload
}

fn set_effect(
    effect_id: u8,
    bright: u8,
    speed: Option<u8>,
    direction: Option<u8>,
    rainbow: Option<u8>,
    r: Option<u8>,
    g: Option<u8>,
    b: Option<u8>,
    group: Option<u8>,
    super_lock: Option<u8>,
    anti_ghosting: Option<u8>,
    polling_rate: Option<u8>,
) -> [u8; 64] {
    let mut payload: [u8; 64] = [0; 64];
    payload[0] = 0x04; // HID Report ID
    payload[3] = 0x06; // CMD
    payload[4] = 0x1a; // length 26-bytes
    payload[9] = effect_id;
    payload[10] = bright;
    payload[11] = speed.unwrap_or(0x04);
    payload[12] = direction.unwrap_or(0x0);
    payload[13] = rainbow.unwrap_or(0x0);
    payload[14] = r.unwrap_or(0xff);
    payload[15] = g.unwrap_or(0xff);
    payload[16] = b.unwrap_or(0xff);
    payload[26] = group.unwrap_or(0x0); // group 0 is colour scheme for surmount effect
    payload[28] = anti_ghosting.unwrap_or(0x1); // active
    payload[29] = super_lock.unwrap_or(0x0); // unlocked by default
    payload[30] = polling_rate.unwrap_or(0x0); // at 1000Hz

    let checksum: [u8; 2] = calculate_checksum(&mut payload).to_le_bytes();
    payload[1..3].copy_from_slice(&checksum); // appending checksum
    // all zero beyond
    payload
}

fn calculate_checksum(payload: &[u8; 64]) -> u16 {
    let mut checksum: u16 = 0;
    for i in 3..64 {
        checksum += u16::from(payload[i]);
    }
    checksum
}

fn end_transaction() -> [u8; 64] {
    let mut payload: [u8; 64] = [0; 64];

    payload[0] = 0x04; // HID Report ID
    payload[3] = 0x02; // CMD
    payload[4] = 0x00; // length 26-bytes

    let checksum: [u8; 2] = calculate_checksum(&mut payload).to_le_bytes();
    payload[1..3].copy_from_slice(&checksum); // appending checksum
    payload
}

fn main() {
    println!("Printing all available hid devices:");

    match HidApi::new() {
        Ok(api) => {
            let mut dev = None;
            for device in api.device_list() {
                if device.vendor_id() == 0x320F
                    && device.product_id() == 0x505B
                    && device.usage_page() >= 0xFF00
                    && device.interface_number() == 1
                {
                    dev = Some((device.open_device(&api)).unwrap());
                    println!(
                        "Found It : {:04x}:{:04x}",
                        device.vendor_id(),
                        device.product_id()
                    );
                    break;
                }
            }
            let dev = dev.expect("Device Not Found");
            let r1 = dev.write(&begin_transcation());
            let r2 = dev.write(&set_effect(
                0x06,       // Normal (solid)
                0x04,       // Brightness max
                None,       // speed
                None,       // direction
                Some(0x00), // rainbow off (custom RGB)
                Some(1),    // R
                Some(32),   // G
                Some(32),   // B
                None,       // group
                None,       // super_lock
                None,       // anti_ghosting
                None,       // polling_rate
            ));
            let r3 = dev.write(&end_transaction());
            let r4 = dev.write(&get_effect());
            println!("write results: {r1:?}, {r2:?}, {r3:?} {r4:?}");

            let mut buf = [0u8; 64];
            while let Ok(n) = dev.read_timeout(&mut buf, 100) {
                if n == 0 {
                    break;
                }
                if buf[3..5] == [0x05, 0x1a] {
                    println!("get_effect: {:02x?}", &buf[..n]);
                    break;
                }
            }
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }
}
