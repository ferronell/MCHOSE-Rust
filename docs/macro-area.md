# Macro area (0x0c read / 0x0d write) — ACE68 V2-III

Source: vendor WebHID bundle `re/1266-*.js` (modules `14905` device class,
`80929`/`82398` codecs, `91972` constants, `49486` area sizing), verified on
hardware by `examples/verify_macros.rs`.

## Sizing

`49486.v(deviceType, supportMultiProfile, supportOrderProfile)`:
multi-profile without order-profile (this board, deviceType 210) →
`{size: 2048, shared: false}`. One 2048-byte area per profile, addressed as
`profile * 2048 + offset`. `maxMacroPacketCount = ceil(2048/56) = 37`.

## Layout

| Offset | Size | Contents |
|--------|------|----------|
| 0      | 32   | 16 × u16 LE body offsets, one per macro slot |
| 32     | 2    | `81 7e` marker; when present, per-slot types follow |
| 34     | 16   | per-slot macro type (0 once, 1 repeat-while-held, 2 toggle) |
| 50     | 2    | `4d 43` ("MC") marker |
| 52     | 2    | u16 LE cloud-info offset = 64 + body length |
| 64     | …    | macro bodies; first 4 bytes are the shared empty terminator `00 00 80 00` |
| cloud  | 96   | 16 × 6-byte cloud-info records (zero for local macros) |

Identical action lists share one body offset. Empty slots all point at 64.
The vendor writes the whole area including trailing zeros, so a freshly packed
buffer is safe to write verbatim; a raw area read from the board may instead
end at the last used byte, so compare parsed slots rather than raw padding when
judging whether anything changed.

## Action record (4 bytes)

```
[delay_lo, delay_hi, flags, code]
flags: bit7 = last record of the macro
       bit6 = press (down) when set, release when clear
       bits0..5: 2 = keyboard key, 1 = modifier, 3 = mouse button, 0 = delay only
code:  HID usage; for modifiers `1 << (usage - 224)`
```

- Delay < 5 ms is stored as 4 and means "no wait" (dropped when decoding).
- A record pairs an event with the wait before the next event; the closing
  record's delay is a marker, not a real wait.
- Empty macro = the single record `00 00 80 00`.

## Binding a macro to a key

Keymap record `[0x21, macroIndex, macroType]` (`KEY_TYPE_CONFIG.Macro.type =
0x21`). Also valid as an MT hold/tap action: MT slot bytes become
`[tap_type, tap_c1, tap_c2, 0x21, macroIndex, 0]` and the key's keymap record
stays `[0x92, mtSlot, delay/10]`.

## Names and default delay

`getMacroState`/`setMacroState` store `[name, type, defaultDelay,
enableDefaultDelay]` per slot as JSON in the custom-param region (`0xf1`/`0xf2`,
offset `max_custom_param_size`, 1120 bytes). Not required for a macro to fire;
left untouched by the Rust UI, so the vendor web driver shows these macros with
blank names.

## Hardware behaviour

- Macro flash commits asynchronously and, in testing, only once the slot is
  bound to a key. Write the binding first, then the area, and poll read-back
  (up to 8 s) rather than assuming a fixed delay.
