# PhantomTKL Rust Protocol Implementation Specification

This Section tells how the new protocol is implemented in rust

---

## 1. Crate Structure

```text
backend/
├── lib.rs       # exposes the modules
├── protocol.rs  # Contains Constants, enums, `EffectConfig`, packet builders, checksum, parsers
├── device.rs    # Contains Keyboard Wrapper structure
└── main.rs      # Test Functions
```

**Dependencies:**
- `hidapi = "2.6.7"` (Linux `hidraw`/`libudev`, macOS IOKit)
- `serde = { version = "1.0.230", features = ["derive"] }`


---

## 2. Constants

### Protocol Constants (`phantom_tkl::protocol`)

| Constant | Type | Value | Description |
|---|---|---|---|
| `REPORT_ID` | `u8` | `0x04` | HID Output/Input Report ID (`payload[0]`) |
| `CMD_BEGIN` | `u8` | `0x01` | Start transaction |
| `CMD_COMMIT` | `u8` | `0x02` | Commit/end transaction |
| `CMD_GET_EFFECT` | `u8` | `0x05` | Read current 26-byte lighting & system state |
| `CMD_SET_EFFECT` | `u8` | `0x06` | Write 26-byte lighting & system state |
| `CMD_GET_KEYMAP` | `u8` | `0x07` | Read 384-byte keymap table (7 chunks) |
| `CMD_GET_PER_KEY` | `u8` | `0x0a` | Read 384-byte per-key RGB slot (7 chunks) |
| `CMD_SET_PER_KEY` | `u8` | `0x0b` | Write 384-byte per-key RGB slot (7 chunks) |
| `CMD_GET_LED_MAP` | `u8` | `0x1b` | Read 128-byte physical-slot → LED map (3 chunks) |
| `EFFECT_LEN` | `u8` | `0x1a` | Payload length (26 bytes) for `GET_EFFECT` / `SET_EFFECT` |
| `TRANSACTION_LEN` | `u8` | `0x00` | Payload length (0 bytes) for `BEGIN` / `COMMIT` |

### Chunk Tables (`(length, offset)`)

#### `LED_MAP_CHUNKS` (Total: `56 + 56 + 16 = 128` bytes)

| Chunk | Length (`hex` / `dec`) | Offset (`hex` / `dec`) |
|---|---|---|
| `0` | `0x38` (56) | `0x00` (0) |
| `1` | `0x38` (56) | `0x38` (56) |
| `2` | `0x10` (16) | `0x70` (112) |

#### `PER_KEY_CHUNKS` (Total: `6 × 56 + 48 = 384` bytes, keymap and per-key RGB)

| Chunk | Length (`hex` / `dec`) | Offset (`hex` / `dec`) |
|---|---|---|
| `0` | `0x38` (56) | `0x000` (0) |
| `1` | `0x38` (56) | `0x038` (56) |
| `2` | `0x38` (56) | `0x070` (112) |
| `3` | `0x38` (56) | `0x0a8` (168) |
| `4` | `0x38` (56) | `0x0e0` (224) |
| `5` | `0x38` (56) | `0x118` (280) |
| `6` | `0x30` (48) | `0x150` (336) |

### Hardware Match Constants (`phantom_tkl::device`)

| Constant | Type | Value | Description |
|---|---|---|---|
| `VID` | `u16` | `0x320F` | USB Vendor ID (Evision) |
| `PID` | `u16` | `0x505B` | USB Product ID (Phantom TKL) |
| `INTERFACE` | `i32` | `1` | Composite vendor HID interface |
| `USAGE_PAGE_MIN` | `u16` | `0xFF00` | Vendor-defined HID usage page floor |

---

## 3. Data Types (`phantom_tkl::protocol`)

### `Effect Enum`

- Implements `TryFrom<u8, Error = String>`.
- Value `19` and any value outside `{1..=18, 20}` returns `Err("Invalid Effect value: {value}")`.

### `PollingRate Enum`

- Implements `TryFrom<u8, Error = String>`.
- Any value outside `0..=3` returns `Err("Invalid Polling Rate: {value}")`.

### `EffectConfig Struct`
It is A struct that contains the information of the effect config which can be later turned into 
a payload using generators
#### `Default` Values of EffectConfig Struct

| Field | Default | Notes |
|---|---|---|
| `effect` | `Effect::Static` | `6` |
| `bright` | `4` | Max brightness (`0..=4`) |
| `speed` | `2` | Mid speed (`0` fastest .. `4` slowest) |
| `direction` | `false` | `0` |
| `rainbow` | `false` | Custom RGB mode |
| `r`, `g`, `b` | `255, 255, 255` | White |
| `group` | `0` | Surmount palette (`0..=3`, UI `Group = group + 1`) |
| `anti_ghosting` | `true` | N-Key Rollover enabled (`1`) |
| `super_lock` | `false` | Super/Windows key unlocked (`0`) |
| `wasd_swap` | `false` | Normal WASD/Arrow layout (`0`) |
| `polling_rate` | `PollingRate::Hz1000` | `0` |
| `custom_slot` | `0` | Active custom per-key RGB slot (`0..=9`) |

#### Byte Offset Mapping (`SET_EFFECT` / `GET_EFFECT`)

| Byte(s) | Field | Wire Encoding |
|---|---|---|
| `0` | `report_id` | `REPORT_ID` (`0x04`) |
| `1..3` | checksum | `uint16_le` = `sum(payload[3..64])` |
| `3` | command | `CMD_SET_EFFECT` (`0x06`) or `CMD_GET_EFFECT` (`0x05`) |
| `4` | length | `EFFECT_LEN` (`0x1a`) |
| `5..7` | offset | `uint16_le` (`0x0000` for effect commands) |
| `7` | status | `0x00` on request and OK response |
| `9` | `effect` | `Effect as u8` / `Effect::try_from(resp[9])?` |
| `10` | `bright` | `u8` (`0..=4`) |
| `11` | `speed` | `u8` (`0..=4`, inverted) |
| `12` | `direction` | `bool` (`0` / `!= 0`) |
| `13` | `rainbow` | `bool` (`0` / `!= 0`) |
| `14` | `r` | `u8` (`0..=255`) |
| `15` | `g` | `u8` (`0..=255`) |
| `16` | `b` | `u8` (`0..=255`) |
| `26` | `group` | `u8` (`0..=3`) |
| `27` | `wasd_swap` | `bool` (`0` / `!= 0`) |
| `28` | `anti_ghosting` | `bool` (`0` / `!= 0`) |
| `29` | `super_lock` | `bool` (`0` / `!= 0`) |
| `30` | `polling_rate` | `PollingRate as u8` / `PollingRate::try_from(resp[30])?` |
| `33` | `custom_slot` | `u8` (`0..=9`) |

All other bytes are set to `0x00`.

---

## 4. Packet Builders & Parsers (`impl EffectConfig`)

| Method | Signature | Behavior |
|---|---|---|
| `begin_transaction` | `() -> [u8; 64]` | Builds `CMD_BEGIN` (`0x01`), length `0x00`, computed checksum |
| `end_transaction` | `() -> [u8; 64]` | Builds `CMD_COMMIT` (`0x02`), length `0x00`, computed checksum |
| `build_set_effect` | `(&self) -> [u8; 64]` | Packs all 14 fields into offsets listed above, computes checksum |
| `build_get_effect` | `() -> [u8; 64]` | Builds `CMD_GET_EFFECT` (`0x05`), length `0x1a`, precomputed checksum `[0x1f, 0x00]` |
| `parse_get_effect` | `(resp: &[u8; 64]) -> Result<Self, String>` | Validates `resp[0] == 0x04`, `resp[3] == 0x05`, `resp[4] == 0x1a`, `resp[7] == 0x00`; returns `"Invalid GET_EFFECT Response Header"` on mismatch |
| `build_led_map_chunks` | `() -> [[u8; 64]; 3]` | Builds 3 `CMD_GET_LED_MAP` packets using `LED_MAP_CHUNKS` |
| `build_keymap_chunks` | `() -> [[u8; 64]; 7]` | Builds 7 `CMD_GET_KEYMAP` packets using `PER_KEY_CHUNKS` |
| `build_get_custom_colors` | `(slot: u8) -> Result<[[u8; 64]; 7], String>` | Rejects `slot >= 10` (`"Invalid Slot {slot}"`); builds 7 `CMD_GET_PER_KEY` packets with `addr = (slot as u16) * 512 + chunk_offset` |
| `build_set_custom_colors` | `(slot: u8, rgb: &[u8; 384]) -> Result<[[u8; 64]; 7], String>` | Rejects `slot >= 10`; copies `rgb[offset..offset + len]` into `payload[8..8 + len]` with `addr = (slot as u16) * 512 + chunk_offset` |
| `get_checksum` | `(payload: &[u8; 64]) -> u16` | Sums `payload[3..64]` as `u16` (max possible sum `61 * 255 = 15555`, cannot overflow `u16`); callers encode with `.to_le_bytes()` into `payload[1..3]` |

> **Slot Addressing:** Each custom RGB slot holds 384 bytes (`128` Keys (LEDs) × `3` RGB bytes) aligned on a **512-byte stride ** align means the end address is divisible by 512 (`base_address = slot * 512`). 
Valid slots are `0..=9`.

---

## 5. HID Transport API (`phantom_tkl::device::Keyboard`)

`Keyboard` owns a single `hidapi::HidDevice` handle opened on the vendor HID interface.

### Methods

| Method | Signature | Transaction | Timeout | Error Cases |
|---|---|---|---|---|
| `open` | `() -> Result<Self, String>` | None | None | `HidApi::new()` error, `open_device()` error, or `"Device Not Found"` |
| `send_and_drain` | `(&self, pkt: &[u8; 64]) -> Result<(), String>` | No | `100 ms` per read | `write()` error; drains `EP 0x82` until `n == 0` |
| `apply` | `(&self, cfg: &EffectConfig) -> Result<(), String>` | `BEGIN` → `SET_EFFECT` → `COMMIT` | `100 ms` per drain | Propagates `send_and_drain` errors |
| `read_state` | `(&self) -> Result<EffectConfig, String>` | No | `100 ms` | Matches `buffer[3..5] == [0x05, 0x1a]`; else `"No GET_EFFECT response"` |
| `read_led_map` | `(&self) -> Result<[u8; 128], String>` | No | `100 ms` per chunk | Matches `buffer[3..7] == payload[3..7] && buffer[7] == 0x00`; else `"No GET_LED_MAP response"` |
| `read_keymap` | `(&self) -> Result<[u8; 384], String>` | `BEGIN` → 7× `GET_KEYMAP` → `COMMIT` | `100 ms` per chunk | Matches `buffer[3..7] == payload[3..7] && buffer[7] == 0x00`; else `"No GET_KEYMAP response"` |
| `get_custom_colors` | `(&self, slot: u8) -> Result<[u8; 384], String>` | `BEGIN` → 7× `GET_PER_KEY` → `COMMIT` | `100 ms` per chunk | Invalid slot, or `"No GET_PER_KEY response"` |
| `set_custom_colors` | `(&self, slot: u8, rgb: &[u8; 384]) -> Result<(), String>` | `BEGIN` → 7× `SET_PER_KEY` → `COMMIT` | `100 ms` per drain | Invalid slot, or write error |

### Device Matching (`Keyboard::open`)

Selects the HID interface by matching these 4 conditions :

```rust
device.vendor_id() == VID               // 0x320F
    && device.product_id() == PID       // 0x505B
    && device.usage_page() >= USAGE_PAGE_MIN // >= 0xFF00
    && device.interface_number() == INTERFACE // 1
```

### Transaction & Chunk Read Flow

```mermaid
sequenceDiagram
    participant Host as Keyboard (Rust)
    participant Dev as Phantom TKL (EP 0x82)

    Host->>Dev: BEGIN (0x01, len=0x00)
    Dev-->>Host: Echo (drained via read_timeout 100ms)
    loop Each chunk in PER_KEY_CHUNKS (0..7)
        Host->>Dev: CMD + len + addr (64 bytes)
        Dev-->>Host: Response (check buf[3..7] == req[3..7] && buf[7] == 0x00)
        Note over Host: Copy buf[8..8+len] into output[off..off+len]
    end
    Host->>Dev: COMMIT (0x02, len=0x00)
    Dev-->>Host: Echo (drained via read_timeout 100ms)
```
