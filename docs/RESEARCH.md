# Research Done while Reversing The Driver  
Evision RGB Keyboard (`320F:505B`) 
The Vendor : Evision  Vendor ID :(320F)
Product ID: 505B

---

## 1. USB Device & Interfaces

- **Interface 0**: Boot Keyboard, Interrupt IN `EP 0x81` (79-byte report descriptor)
- **Interface 1**: Composite HID, Interrupt IN `EP 0x82` (194-byte report descriptor)
  - Report ID `1`: Keyboard bitmap (120 bits Input)
  - Report ID `2`: System Control (3 bits Input)
  - Report ID `3`: Consumer Control (16-bit Input; e.g. `03 ea 00` Vol−, `03 e9 00` Vol+, `03 55 05` / `03 6a 05` / `03 6a 06` / `03 01 04` on `Fn` RGB hotkeys)
  - Report ID `4`: Vendor Page (`0xFF00`), **63 bytes Output + 63 bytes Input** (64 bytes total on wire including Report ID `0x04`)
  - Report ID `5`: Mouse

---

## 2. Transport & Packet Framing (Report ID `0x04`)

All PC-to-keyboard configuration traffic uses **HID `SET_REPORT` (Output, Report ID `0x04`)** on Interface 1:

The Fields In HID Data Payload Found
```text
bmRequestType = 0x21
bRequest      = 0x09 (SET_REPORT)
wValue        = 0x0204 (Output, Report ID 4)
wIndex        = 1 (Interface 1)
wLength       = 64
```

Every `SET_REPORT` receives a zero-length status stage on Endpoint 0, followed by a 64-byte Report ID `0x04` packet on **Interrupt IN `Endpoint 0x82`**:
- For **write/control** commands (`01 00`, `02 00`, `05 01`, `06 1a`, `0b 38`/`0b 30`), `EP 0x82` echoes the exact 64-byte report back (383/383 verified).
- For **read** commands (`03 22`, `05 1a`, `07 38`/`07 30`, `1b 38`/`1b 10`), `EP 0x82` returns the 64-byte response with the same 8-byte header and device data in `payload[8..63]`

### 64-Byte Report Layout

```text
Offset  Size  Field        Description
------  ----  -----------  -----------------------------------------------------
0       1     report_id    Always 0x04
1..2    2     checksum     uint16_le = sum(payload[3:64]) & 0xFFFF (409/409 verified)
3       1     cmd          Command opcode (see table below)
4       1     length       Payload data length in bytes (0x00..0x38)
5..7    3     offset       uint24_le byte offset for chunked reads/writes (else 0)
8..63   56    data         Command-specific payload (zero-padded to 64 bytes)
```

Checksum Here is the sum of 3-64 bytes and then followed by a bitwise or with 0xFFF so it does not overflow 

### Command Opcodes (`payload[3]`)

| `cmd` (`b3`) | `len` (`b4`) | Direction | Name | Description |
|---|---|---|---|---|
| `0x01` | `0x00` | Host → Dev | `BEGIN` | Starts a transaction (`04 01 00 01 00 ...`) |
| `0x02` | `0x00` | Host → Dev | `COMMIT` | Ends a transaction (`04 02 00 02 00 ...`) |
| `0x03` | `0x22` | Read (`0x82`) | `GET_FW_INFO` | Returns 34 bytes of device/firmware info (`aa 55 00 00 0d 80 50 00 02 ...`) |
| `0x05` | `0x01` | Host → Dev | `GET_STATUS` | Polled after hardware `Fn` key events before `05 1a` |
| `0x05` | `0x1a` | Read (`0x82`) | `GET_EFFECT` | Returns current 26-byte lighting state in `payload[8..33]` |
| `0x06` | `0x1a` | Host → Dev | `SET_EFFECT` | Writes 26-byte lighting state in `payload[8..33]` |
| `0x07` | `0x38`/`0x30` | Read (`0x82`) | `GET_KEYMAP` | Reads 384 bytes (`0x180`, 7 chunks) of keymap/profile table |
| `0x0a` | `0x38`/`0x30` | Read (`0x82`) | `GET_PER_KEY` | Reads 384 bytes (`0x180`, 7 chunks) of custom per-key RGB for a slot (`offset = slot * 512 + chunk_off`) |
| `0x0b` | `0x38`/`0x30` | Host → Dev | `SET_PER_KEY` | Writes 384 bytes (`0x180`, 7 chunks) of custom per-key RGB for a slot (`offset = slot * 512 + chunk_off`) |
| `0x1b` | `0x38`/`0x10` | Read (`0x82`) | `GET_LED_MAP` | Reads 128 bytes (`0x80`, 3 chunks at offsets `0x00, 0x38, 0x70`) mapping physical slots to LED indices |

Every `SET_EFFECT` (`06 1a`) and `SET_PER_KEY` (`0b ..`) update is bracketed by `BEGIN` → write(s) → `COMMIT`.

---

## 3. Fields in `SET_EFFECT` / `GET_EFFECT` 64-Byte Payload

Unified byte-by-byte layout for `SET_EFFECT` (`0x06 0x1a`) and `GET_EFFECT` (`0x05 0x1a` response):

| Byte(s) | Size | Field | Values / Encoding | Notes / Evidence |
|---|---|---|---|---|
| `0` | 1 | `report_id` | `0x04` | Always `0x04` (HID Report ID 4) |
| `1..2` | 2 | `checksum` | `uint16_le` | `sum(payload[3:64]) & 0xFFFF` (409/409 verified) |
| `3` | 1 | `cmd` | `0x06` (`SET_EFFECT`) / `0x05` (`GET_EFFECT`) | Command opcode |
| `4` | 1 | `length` | `0x1a` (26 bytes) | Payload length (`payload[8..33]`) |
| `5..6` | 2 | `offset` | `uint16_le` | Byte offset for chunked reads/writes (`0x0000` for `SET_EFFECT` / `GET_EFFECT`) |
| `7` | 1 | `status` | `0x00` (req) / status (resp) | `0x00` on host requests; `0xFE` / `0xFF` indicates error on device reply |
| `8` | 1 | `bank` | `0x00` | Settings-bank selector (`0x00` for runtime profile) |
| `9` | 1 | `effect_id` | `0x01` .. `0x12` (1..18) | Mapped to all 18 UI effects (see Section 4) |
| `10` | 1 | `brightness` | `0x00` .. `0x04` (0 = min/off, 4 = 100% max) | Swept `0→4` in `t=78..107s`; `0x04` matches max slider in all 18 screenshots |
| `11` | 1 | `speed` | `0x00` .. `0x04` (**inverted**: `0x00` = fastest, `0x04` = slowest) | Swept `0→4` in `t=122..143s`; `0x04` matches far-left Speed slider in all 18 screenshots |
| `12` | 1 | `direction` | `0x00` or `0x01` | `0x01` = 1st radio (`Outside`, `Down To`, `Clockwise`, `From right to left`); `0x00` = 2nd radio (`From the inside`, `Bottom-up`, `Anticlockwise`, `From left to right`) |
| `13` | 1 | `rainbow` | `0x00` = Custom RGB, `0x01` = Rainbow / Multi-color | `0x01` during rainbow/white default (`G003..G090`), `0x00` when custom RGB color is active (`G091..G152` & all 18 screenshots) |
| `14` | 1 | `red` | `0x00` .. `0xFF` | Matches UI `R` field (`0`, `234`, `255`, `141`, etc.) |
| `15` | 1 | `green` | `0x00` .. `0xFF` | Matches UI `G` field (`153`, `0`, `255`, etc.) |
| `16` | 1 | `blue` | `0x00` .. `0xFF` | Matches UI `B` field (`255`, `86`, `0`, `141`, etc.) |
| `17..25` | 9 | `reserved_17_25` | `0x00` | Always `0x00` in all 122 writes |
| `26` | 1 | `group` | `0x00` .. `0x03` (`Group = b26 + 1`) | Observed `0x00..0x03` on **Surmount** (`0x11`); `b26=0x03` matches `Group 4` in `230012.png` |
| `27` | 1 | `wasd_swap` | `0x00` = Normal, `0x01` = Swapped | WASD / Arrow keys swap (`0x00` default) |
| `28` | 1 | `nkro` | `0x00` = 6KRO, `0x01` = NKRO (default `0x01` in capture) | **N-Key Rollover / Anti-Ghosting** |
| `29` | 1 | `win_lock` | `0x00` = Unlocked, `0x01` = Locked | Hardware-verified: `b29` controls **Windows/Super Key Lock** (`1` = locked, `0` = unlocked) |
| `30` | 1 | `polling_rate` | `0x00` = 1000 Hz, `0x01` = 500 Hz, `0x02` = 250 Hz, `0x03` = 125 Hz | Default `0x00` (1000 Hz); decreased `01 → 02 → 03 → 00` in `t=450.00–451.74s` (`G149–G152`), **Polling Rate** |
| `31..32` | 2 | `reserved_31_32` | `0x00` | Always `0x00` |
| `33` | 1 | `custom_slot` | `0x00` .. `0x09` (0–9) | Active **Custom Mode** per-key RGB slot (`effect_id = 0x14`) |
| `34..63` | 30 | `padding` | `0x00` | Zero-padded to 64 bytes |

---

## 4. Effect IDs (`byte 9`) & UI Mapping

| ID (`hex`) | ID (`dec`) | Effect Name | Notes / Direction (`b12=1` / `b12=0`) |
|---|---|---|---|
| `0x01` | 1 | **Corrugated** | `From right to left` / `From left to right` |
| `0x02` | 2 | **Cloud** | `From right to left` / `From left to right` |
| `0x03` | 3 | **Serpentine** | `Clockwise` / `Anticlockwise` |
| `0x04` | 4 | **Spectrum** | None |
| `0x05` | 5 | **Breath** | None |
| `0x06` | 6 | **Normal** | None |
| `0x07` | 7 | **Reaction** | None |
| `0x08` | 8 | **Ripples** | None |
| `0x09` | 9 | **Traverse** | None |
| `0x0a` | 10 | **Stars** | None |
| `0x0b` | 11 | **Flowers** | None |
| `0x0c` | 12 | **Roll** | `Down To` / `Bottom-up` |
| `0x0d` | 13 | **Wave** | None |
| `0x0e` | 14 | **Cartoon** | None |
| `0x0f` | 15 | **Rain** | None |
| `0x10` | 16 | **Scan** | None |
| `0x11` | 17 | **Surmount** | Uses `Group 1..4` at `b26` (no Speed slider) |
| `0x12` | 18 | **Speed** | `Outside` / `From the inside` |
| `0x14` | 20 | **Custom** | Per-key RGB via `0x0a`/`0x0b`, slot `0..9` in `b33` |

---

## 5. Custom Mode (Per-Key RGB)

To activate and paint **Custom Mode**:

1. **Write per-key RGB (`cmd = 0x0b`)** inside a `BEGIN` (`0x01`) → chunks → `COMMIT` (`0x02`) transaction:
   - Each slot holds **384 bytes** (`128` LED indices × `3` bytes `R, G, B`).
   - Slots `0..9` use a **512-byte address stride** (`base = slot * 512`), even though only 384 bytes are transferred.
   - Split the 384 bytes into **7 chunks** (`6 × 56` bytes + `1 × 48` bytes):
     - Chunk `0..5`: `len = 0x38` (56), `offset = base + (i * 0x38)` (`0x000, 0x038, 0x070, 0x0a8, 0x0e0, 0x118`)
     - Chunk `6`: `len = 0x30` (48), `offset = base + 0x150`
   - Read back a slot with `cmd = 0x0a` using the same 7 offsets/lengths.
   - Physical key slot → LED index mapping is read via `GET_LED_MAP` (`cmd = 0x1b`, 128 bytes).
2. **Activate Custom Mode (`cmd = 0x06 0x1a`)**:
   - Set `b9 (effect_id) = 0x14` (20)
   - Set `b33 (custom_slot) = slot` (`0x00..0x09`)
   - Set `b10 (brightness) = 0..4` (speed/rainbow/direction are unused).

---
