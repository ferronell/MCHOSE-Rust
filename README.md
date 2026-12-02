# MCHOSE Rust

An independent Rust implementation of the MCHOSE M HUB keyboard configurator,
targeting the ACE68 V2-III (`VID 0x3837`, `PID 0x3024`) over its `0x55`/`0xAA`
HID protocol.

## Status

**Milestone 3 — full keymap, Fn layers, lighting, performance and per-key
switches, all writing real hardware.**

Implemented and verified on a live board:

### Keymap
- 12 keymap areas: 3 onboard profiles x {Windows, macOS} x {base, Fn}
  (512-byte stride, read with command `0x08`, written with `0x09`)
- Record format `[type, code1, code2]` with `0x10` keyboard page, `0x30`
  consumer page and `0xF0` vendor functions — established by writing each form
  and reading it back
- Per-key writes use the vendor's single 56-byte window anchored at the changed
  record, then re-read the layer to verify
- Onboard profile switching through the base block (`0x04` read / `0x0e` write)
- Factory reset (`0xee`, target `0xff` = everything)

### Function config (per profile, 64 bytes at `0x05`/`0x06`)
- Lighting: effect (all 24 the firmware accepts, each verified by read-back),
  brightness, speed, colour, single-colour mode, and the side-light band
- Performance: report rate, debounce level, dead zone, tachyon/fast trigger,
  bottom-out rapid trigger, RT smart, travel check, Alt+Tab / Alt+F4 locks,
  Lock Win
- Read-only telemetry: battery level and charging state

### Per-key switches (1024 bytes per profile at `0xa0`/`0xa1`)
- Actuation, rapid-trigger press/release, press/release dead zone, press/release
  precision, key mode; plus a set-all actuation helper
- Writes only the 56-byte windows that changed and verifies the full area

### Function picker
- 193 assignable functions in 10 groups, generated from the vendor key table
  (`gen_keycodes.py` → `src/keycodes.rs`): letters, numbers, punctuation,
  modifiers, function keys, editing/navigation, media, Windows shortcuts,
  macOS shortcuts, and vendor system functions including **Fn**

### Advanced keys (`src/advanced.rs`)
- **Rapid trigger**: per-key press/release distances on the Switches tab
- **Snap tap (SOCD)**: bind two keys as a pair with mirrored target indices
- **Hold/tap (MT)**: tap and hold actions plus delay; useful for tap-CapsLock /
  hold-Fn style bindings
- **Toggle (TGL)**: press to toggle a key on/off
- **Dynamic keystroke (DKS)**: four actuation points and four output actions
- Areas are read with `0xa2`/`0xa4`/`0xa6` and written with `0xa3`/`0xa5`/`0xa7`;
  round-trips verified on hardware

### UI
- Keys tab with per-layer editing and the Fn-layer function printed as a second
  legend under each keycap
- Lighting, Performance, Switches and **Advanced** tabs
- Only changed records are written on Apply, each verified by read-back

Not implemented:
- Macros (`0x0c`/`0x0d`) — the area is readable but the action encoding needs
  the vendor's macro editor to decode
- Custom Unicode symbol output — not a native HID keycode on this firmware;
  would need a macro that drives the OS Unicode input method
- Firmware update, per-key calibration, realtime light streaming

## Build

```sh
cargo build
cargo test
cargo build --release --bin mchose-ui
```

## Launch the UI

```sh
cargo run --release --bin mchose-ui
```

Pick a profile (1-3), choose a layer (Windows/macOS x Base/Fn), click a key, pick
a function, then **Apply**. Every write is verified by re-reading the board; the
status bar reports what landed.

## Hardware probes

Each of these is a standalone `examples/` binary that reads or writes the board
and restores what it changed. They are the evidence behind the protocol notes:

```sh
cargo run --release --example probe_extras        # read every config region
cargo run --release --example dump_layers         # dump all 12 keymap areas
cargo run --release --example record_encoding     # which record types are accepted
cargo run --release --example probe_lighting      # every lighting effect id
cargo run --release --example probe_profile       # profile switching
cargo run --release --example config_write        # func-config and RT round-trips
cargo run --release --example apply_path          # end-to-end UI apply path
cargo run --release --example verify_advanced     # DKS/MT/TGL round-trips
cargo run --release --example verify_fn_remap     # remap a key to Fn and restore
```

## Protocol reference

Recovered from the M HUB renderer at `https://www.mchose.com.cn/` (bundles under
`re/`) and verified against live captures plus byte-exact hardware round-trips.
Packet layout, command table and record encodings are documented in the module
headers of `src/ace68.rs`, `src/func_config.rs` and `src/travel.rs`.
