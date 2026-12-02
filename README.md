# MCHOSE Rust

An independent Rust implementation of the MCHOSE M HUB keyboard configurator.

## Status

**Milestone 1 — protocol foundation, hardware validation in progress.**

Implemented and tested:
- 63-byte packet framing with 56-byte payload chunks
- Vendor checksum seeded by the HID report ID (0 for ACE68 V2)
- Keymap get/set command encoding (reports 131 and 3)
- ACE68 V2 device identification (VID `0x3837`, PID `0x3024`, config interface MI_01 with usage page 1 / usage 0)
- Emulator with read/write keymap round-trip
- Explicitly gated physical HID transport (`MCHOSE_ALLOW_PHYSICAL=1`)

Hardware status:
- Live board enumerates as "Ace 68 V2-III" with 7 HID collections
- MI_01 exposes 64-byte input/output reports with no report IDs
- Firmware query is implemented but has not yet returned a response while the elevated M HUB app is running

Not yet implemented:
- UI
- Macros, lighting, performance settings
- Advanced keys (SOCD/DKS/MT/TGL), actuation, Rapid Trigger
- Profiles, firmware update, calibration

## Build

```sh
cargo build
cargo test
```

## Scan for devices (read-only)

```sh
cargo run --bin mchose-scan
```

## Physical device access

Physical HID access requires the environment variable `MCHOSE_ALLOW_PHYSICAL=1`.
The CLI currently opens devices without writing configuration:

```sh
MCHOSE_ALLOW_PHYSICAL=1 cargo run --bin mchose-cli
```

## Protocol reference

Recovered from the M HUB renderer at `https://www.mchose.com.cn/`, current bundle
`main-D9IJWHM7.js`. The ACE68 V2 identity was confirmed from the shared-data
bundle at `https://www.mchose.com.cn/cizhou/CZ_SHARED_DATA/`.
