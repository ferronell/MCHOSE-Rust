# ACE68 V2-III Wire Protocol (0x55/0xAA family)

Captured live 2026-12-02 from `www.mchose.com.cn` via WebHID monkey-patch in automation Edge.
This is the protocol the PUBLIC WEB APP uses. The desktop client's `customPage` bundle uses
a different `0x82`-based protocol for other product families.

## Transport

- **Interface:** MI_01 (usage page 1, usage 0) — the config channel
- **Report ID:** 0 (no report IDs in descriptor)
- **Report size:** 64 bytes both directions
- **OUT magic:** `0x55`
- **IN magic:** `0xAA`

## OUT packet layout

```
[0]  = 0x55 (magic)
[1]  = command byte
[2]  = 0x00 (sub-command / reserved)
[3]  = checksum = sum(bytes[4..64]) & 0xFF
[4]  = payload_len (chunk window size, typically 0x38 = 56)
[5]  = arg0 (for chunked reads: offset low byte)
[6]  = arg1 (for chunked reads: offset high byte)
[7..]= args / payload, zero-padded to 64
```

## IN packet layout

```
[0]  = 0xAA (magic)
[1]  = command echo
[2]  = 0x00
[3]  = data_len (actual payload bytes in this packet)
[4]  = chunk_window (0x38 = 56)
[5]  = offset low byte (echo)
[6]  = offset high byte (echo)
[7]  = 0x00
[8..]= payload (up to 56 bytes), 0xFF-padded for flash reads
```

## Commands captured

| Cmd  | Direction | Description |
|------|-----------|-------------|
| 0x03 | OUT→IN    | Get build info → returns date string + model (e.g. "Oct  6 2026,19:36:09GL8KH-PRO") |
| 0x04 | OUT→IN    | Get version → returns `01 03 00 01 02 03 aa bb` |
| 0xF1 | OUT→IN    | Read flash chunk (offset in [5..6] LE) → profile names, config data |
| 0x05 | OUT→IN    | Read keymap chunk (offset in [5..6] LE) → keymap records |
| 0x08 | OUT→IN    | Read full keymap (multi-packet, offsets 0x0800, 0x0838, ...) |
| 0xA0 | OUT→IN    | Read RGB/lighting config |
| 0xA4 | OUT→IN    | Read advanced key config |
| 0xA9 | OUT→IN    | Unknown (sent at connect, payload `01 01`) |

## Chunked reads

For 0xF1 and 0x05:
- Set [4] = chunk size (0x38 = 56 for full chunks, smaller for last chunk)
- Set [5..6] = LE byte offset into the flash region
- Device responds with data at [8..8+chunk_size]
- Offsets observed: 0x0150, 0x0188, 0x01C0, 0x01F8, 0x0230 (step 56)
- Profile names at 0x0150: `["Valorant","Daily Driver","i18n<defaultOnboard>3",""]`

For 0x08 (full keymap dump):
- Offsets start at 0x0800, step 56
- Multiple regions: 0x0800..0x0950 (layer 0), 0x0A00..0x0B50 (layer 1), 0x0C00..0x0D50 (layer 2), 0x0E00..0x0F50 (layer 3)
- Each region has 7 chunks (6 full 56-byte + 1 short 16-byte = 352 bytes = 88 keys * 4 bytes)
- Keymap record = 4 bytes: [modifier, usage_lo, usage_hi, reserved]
  - modifier: 0x10 = no mod, 0xF0 = special/mouse, 0x30 = layer-related
  - usage: HID usage code (e.g. 0x08 = 'e', 0x37 = '.', 0x4B = 'a')

## Connect sequence (observed)

1. Open device
2. Send 0xA9 (payload `01 01`) — unknown init
3. Send 0x03 → get build info
4. Send 0x04 → get version
5. Send 0xF1 chunks → read profile names + config
6. Send 0x08 chunks → read full keymap (all layers)
7. Send 0xA0 chunks → read RGB config
8. Send 0xA4 → read advanced keys
9. Send 0x05 chunks → read current layer keymap

## Verification

Hand-crafted `55 03 00 38 38 00...` sent from the page returned correct build info.
The previous session's `0x82`-based frames were from the wrong product family — that is why
the board never responded to them.
