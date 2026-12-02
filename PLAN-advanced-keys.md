# MCHOSE ACE68 V2-III advanced keys + Fn remap plan

## Verified facts
- This firmware stores keymap as flat 3-byte records `[type, code1, code2]`.
- Advanced key types for this firmware family are `0x90`-`0x95` (not the generic
  `0x22`-`0x24` from the vendor key table):
  - DKS = `0x90`
  - TGL = `0x91`
  - MT = `0x92`
  - RS = `0x93`
  - SOCD = `0x94`
  - LT = `0x95`
- Advanced-key storage areas are readable and writable with existing transport:
  - DKS: read `0xA2`, write `0xA3`, area 768 bytes/profile, 24 bytes/slot, 32 slots.
  - MT: read `0xA4`, write `0xA5`, area 256 bytes/profile, 6 bytes/slot, 42 slots.
  - TGL: read `0xA6`, write `0xA7`, area 128 bytes/profile, 3 bytes/slot, 42 slots.
- Fn key record is `0x32, 0x01, 0x00` (vendor FN1 = Windows Fn layer).
- Rapid trigger per-key lives in existing `0xA0`/`0xA1` 8-byte switch records; no new protocol needed.
- Snap tap = SOCD pair: two keys set to type `0x94`; each record's `code2` holds
  the paired key index, and `code1` carries the slot/priority.
- Hold/tap = MT: 6-byte slot with click key and down key. The tap/hold delay is
  stored in the keymap record (`code2` = delay_ms / 10), not in the MT area.
- Toggle = TGL: 3-byte slot with one key record; press toggles key on/off.
- Dynamic keystroke = DKS: 24-byte slot with 4 actuation points and 4 key actions.

## Not achievable as firmware features
- Custom Unicode symbol remaps (superscript etc.) are **not** native key records. The firmware only knows HID keyboard/consumer/vendor usages. There is no Unicode-output key type in the table. Workaround: store a macro that types the symbol via OS Unicode input (e.g. Alt+X on Windows or Ctrl+Shift+U on Linux), but that is macro territory (`0x0C`/`0x0D`), not a simple remap. We will expose a "Symbol (Unicode)" action in the macro editor instead of faking a keycode.

## Plan
1. Add `src/advanced.rs` with `DksSlot`, `MtSlot`, `TglSlot`, `SocdPair` models + area encode/decode.
2. Extend `Ace68Hid` with `read_dks`, `write_dks`, `read_mt`, `write_mt`, `read_tgl`, `write_tgl` helpers using `read_region`/`write_region`.
3. Add `Fn` to the keycode picker as a vendor special record (`0xF0, 0x01, 0x00`).
4. UI: new "Advanced Keys" tab with:
   - Rapid trigger: per-key RT press/release already in Switches tab; add global toggle link to Performance.
   - Snap tap (SOCD): pick two keys, set priority and direction.
   - DKS: pick a key, set 4 points and 4 actions.
   - Hold/tap (MT): pick a key, set tap action, hold action, delay.
   - Toggle (TGL): pick a key, set the toggled action.
5. UI: add "Fn" to the modifier picker so any key can be remapped to Fn.
6. Macros tab (stretch): if time permits, add a Unicode-symbol macro builder; otherwise document it as future work.

## Verification
- Round-trip read/write of DKS/MT/TGL areas on real hardware.
- Apply a SOCD pair and verify both keys read back with correct mirror indices.
- Apply an MT slot to CapsLock: tap = CapsLock, hold = Fn.
- Apply a TGL slot to a key and verify toggle record.
- All existing 20 test suites still pass.
