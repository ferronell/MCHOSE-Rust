# Milestone 5 — macros, macro-on-hold, Caps+key layer — DONE

Verified on hardware (`examples/verify_macros.rs`, active profile 1):
macro area same-bytes write + read-back, a Num6 macro written and read back
while bound to O, Caps+O→Num6 on the Fn layer, MT slot with tap Esc / hold
macro, and a full byte-exact restore of every area touched.

## What the firmware actually supports (decoded from the vendor bundle)

### Macro area (`0x0c` read / `0x0d` write)
- Ace68 V2 (`deviceType 210`, multi-profile but not order-profile) gets
  `{size: 2048, shared: false}` → **2048 bytes per profile**, addressed as
  `profile*2048 + offset` (vendor `49486.v`, `getMacroBytes`).
- Layout (vendor `14905.X` / `getMacros`):
  - `[0..32)` — 16 little-endian u16 **offset table**, one per macro slot.
  - `[32..64)` — header: `[0x81, 0x7e]`, 16 per-slot `type` bytes,
    `[0x4d,0x43]` ("MC"), u16 LE **cloud-info offset** (= 64 + body length).
  - `[64..)` — macro bodies, concatenated. First body is always the 4-byte
    empty terminator `[00,00,0x80,0x00]`. Identical action lists are deduped
    onto one offset.
  - `[cloudInfoOffset.. +96)` — 16 × 6-byte cloud-info records (all zero for
    local macros).
- Action record = 4 bytes `[delay_lo, delay_hi, flags, code]`
  - `flags bit7` = end of macro; `bit6` = press (down) vs release;
    `bits0..5` = 2 normal key, 1 modifier, 3 mouse button, 0 delay-only.
  - `code` = HID usage; for modifiers `1 << (usage - 224)`.
  - Delays below 5 ms are clamped to 4 (dropped on decode). Delay-only
    records use `code = 0`.
- Keymap record for a macro key = `[0x21, macroIndex, macroType]`
  (`KEY_TYPE_CONFIG.Macro.type = 0x21`; vendor `setKeyBytes ... {type:
  e.Macro.type, code1: m, code2: o.type}`).
- Macro `type`: 0 = one-shot, 1 = loop-while-held, 2 = toggle.
- Names/defaultDelay/enableDefaultDelay live in **custom-param JSON** at
  `0xf1`/`0xf2`, offset `max_custom_param_size + 0`, 1120 bytes — not in the
  macro area. That is the vendor's own metadata store; we do not need to
  touch it for macros to fire, and writing it would put our JSON next to the
  vendor's profile names. Out of scope for the first pass.

### Hold/tap with a macro on hold
The MT area stores two full 3-byte key records (`[click(3), down(3)]`), and
nothing restricts them to keyboard-page records — so
`click = [0x10,0,usage]` and `down = [0x21,macroIndex,type]` is representable
with the existing encoder. The keymap record stays
`[0x92, slot, delay/10]`. **This needs no new protocol, only UI + tests.**
Firmware behaviour (MT with a macro hold action) is the one thing that must be
verified on the board.

### Caps + O → Numpad 6
Two layers exist per profile/OS: base (`kind 0`) and Fn (`kind 1`). The board
ships CapsLock as **MT slot 0**, `92 00 0f` = tap CapsLock / hold Fn with a
150 ms delay, and the MT slot's hold action is the `Fn` record
(`0x32 0x01 0x00`). So holding Caps already activates the Fn layer while
tapping still toggles CapsLock — **Caps + O = Num 6 is exactly "set O's Fn-layer
record to `[0x10,0,0x5e]`"**, which the current remap path already does.

## Implementation plan

1. `src/macros.rs` — `MacroAction` (`Delay(ms)` / `Key{usage,modifiers,down}` /
   `Mouse{button,down}`), `MacroSlot{name,kind,actions}`, 4-byte record
   encode/decode, and `pack_area`/`parse_area` for the whole 2048-byte region
   including offset table, `81 7e` type header and cloud-info block.
   Round-trip unit tests, including dedupe and the empty-slot terminator.
2. `src/ace68.rs` — `MACRO_AREA_SIZE = 2048`, `read_macros(profile)` /
   `write_macros(profile, bytes)` (0x0c/0x0d, 56-byte chunks, read-back
   verify, same write gating as the other areas).
3. `src/advanced.rs` — nothing to change for the wire format; add
   `KEY_TYPE_MACRO = 0x21` and MT helpers so a hold action can be a macro.
4. UI:
   - New **Macros** tab: 16 slots, name, kind (one-shot / hold-loop / toggle),
     action list editor (add key down/up, modifier down/up, delay; move up /
     down; delete), and "Bind to selected key" which writes
     `[0x21, slot, kind]` into the current layer.
   - Advanced → Hold/tap: tap and hold editors gain a **Macro** action type
     with a slot picker, so tap = O and hold = Macro N (or any key) is one
     screen.
   - Advanced → "Caps + key" shortcut section: explains the stock MT binding
     and offers "Bind <key> on the Caps/Fn layer" for the selected key, writing
     the Fn-layer record (default target Num 6 on O).
5. Hardware verification example `examples/verify_macros.rs`:
   - read area, assert it round-trips through pack/parse byte-identically;
   - write a scratch macro into a free slot, read back, compare, restore;
   - bind O on the Fn layer to Num 6, read back, restore;
   - bind a scratch MT slot (tap = Esc, hold = macro) onto a spare key, read
     back, restore. **Every step restores what it changed and asserts byte
     equality**, same discipline as `verify_advanced.rs`.
6. `cargo test`, `cargo build --release`, relaunch `mchose-ui`, commit.

## Explicit limits
- Macro names are not written to the vendor's custom-param JSON, so the MCHOSE
  web driver will show these macros with blank names. The macro itself is fully
  on-board and fires without any software running.
- Custom Unicode output (superscripts) can now be built as a macro that types
  the OS Unicode sequence (Alt + numpad digits, or Ctrl+Shift+U on Linux), but
  that is a macro recipe, not a new keycode.
- If the board's MT implementation refuses a macro record as the hold action,
  that is a firmware limitation — the verification example will show it and the
  UI will say so instead of silently writing a non-working binding.

## Hardware findings during implementation

- The board reads its macro area back with the exact layout above; profile 0
  shipped `81 7e … 4d 43 44 00` with every offset pointing at the shared empty
  terminator at 64, which is byte-for-byte what `pack_area` produces.
- **Macro writes commit asynchronously and only once a slot is bound to a
  key.** Writing a new macro body into an unbound slot reads back stale;
  binding the slot to a key first, then writing, reads back correctly. The
  vendor UI always binds immediately after writing, which hides this.
- `write_macros` therefore polls the read-back for up to 8 s instead of using
  one fixed delay, and the verification example binds before writing.
- A record's delay field is the wait *before the next* event; the closing
  record's delay is a marker, not a real wait. That is how the vendor's
  `ea()`/`er()` pair behaves and my decoder matches it.
