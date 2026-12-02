# Milestone 6 — independent Caps chords and reliable macro saving

## Request
- `1` stays `1`, `Fn+1` stays `F1`, but `Caps+1` can send an independently
  chosen button (and later an onboard macro).
- Applying a macro must not return the slot to blank.

## Hardware/protocol findings before implementation
- The previous "Caps layer" implementation edited Fn-layer records. Since Caps
  holds Fn, that necessarily changes `Fn+key` too and cannot satisfy the request.
- This board exposes only four keymaps per profile: Win base/Fn and Mac base/Fn.
- `0x95`, previously labelled LT in the initial advanced-key notes, is **LT
  (last-key priority)** in the vendor UI. Its animation gives the later of two
  keys priority; it is not layer-tap. There is no third onboard Caps layer.
- An independent Caps chord therefore requires a Windows-level keyboard hook.
  It will be explicit in the UI that Caps chords need `mchose-ui.exe` running.
  Fn-layer and directly bound macro keys remain onboard and work without it.
- The macro firmware only commits a changed body once that slot is bound. The
  previous Apply wrote key bindings and MT first, then tried the macro write;
  after a failure it unconditionally reloaded and overwrote the error status.
  It also offered no way to save a slot for future use if it was unbound.

## Implementation plan
1. Add `src/caps_chords.rs`: per-profile bindings, persistent settings, Caps
   tap-vs-chord arbitration, and output records. `src/caps_hook.rs` is the Win32
   low-level hook; `src/hid_usage.rs` translates HID usages to scan codes.
   **Caps must also be changed from stock MT to a plain CapsLock key**, otherwise
   the board emits F1 before the hook can distinguish Caps+1 from Fn+1.
   Preserve normal CapsLock tapping and leave Fn alone.
2. Add a Caps chords section to the UI: enabled switch, selected physical key,
   output key picker, and macro-slot choice. Store settings in the user's local
   app-data directory rather than in a Git checkout. Add tests for the pure
   chord state machine and settings round-trip.
3. Replace the misleading "Caps + key (custom modifier)" Fn editor with the
   independent-chord editor. Caps conversion to a plain CapsLock key is an
   explicit user action followed by Apply, never a silent profile rewrite.
4. Fix Apply:
   - writes must consume their acknowledgements (`send_checked`), because stale
     ACKs are the actual cause of blank/mismatched macro read-back;
   - key/MT bindings are still applied before macro bodies;
   - reload hardware state first, then set a persistent success/error message;
   - never replace an Apply error with the generic Connected message.
5. Add "Save macro" and "Save + bind to selected key" actions on the Macros tab.
   Saving an unbound slot is supported and must read back exactly; the queued-ACK
   bug, not the firmware, was why it appeared impossible.
## Hardware verification results

### Macro blank-slot bug — root cause and fix (verified)
- **Root cause was queued write ACKs, not the offset table or timing.** Every
  `0x0d` write chunk is acknowledged by an `0xAA 0x0d` echo carrying the same
  payload. `send_only` never read them, so a 2048-byte macro write left 37 ACKs
  queued. The next read consumed those stale ACKs; `exchange` filtered by
  command/offset but eventually timed out or returned a window whose body bytes
  belonged to an earlier chunk, producing the "macro read-back mismatch at byte
  68" failure. The body was in fact already stored correctly.
- Fix: `send_checked` in `ace68.rs` waits for and consumes each write's ACK
  before sending the next chunk. Applied to both `write_region` and
  `remap_key`. No timing hacks or retries remain in `apply_macros`.
- `apply_all` now restores the Apply result after `reload_all`, so a failure
  can no longer be hidden by the generic "Connected" status.
- `examples/verify_macro_save.rs` output on the active profile 1:
  - "slot 1 saved and read back while unbound"
  - "slot 1 also survived Save + bind: 2 steps, kind once"
  - "O binding and macro area restored byte-for-byte; no user config changed."

### Caps chords
- The board has no third layer and `0x95` is last-key priority, so Caps chords
  are software-assisted by necessity. The UI says this explicitly.
- Caps must be converted from stock MT (tap-Caps/hold-Fn) to a plain CapsLock
  record first; otherwise the board emits F1 for Caps+1 before any hook can
  tell it apart from Fn+1. The UI provides the one-click conversion and Apply.
- `examples/verify_caps_chords.rs` passes: plain 1 passthrough, Caps+1 emits
  exactly one Numpad 6 press/release without toggling CapsLock, Fn+1 untouched,
  Caps tap toggles CapsLock once, HID/VK round-trip correct.
- The Win32 hook runs on its own message-loop thread, swallows Caps only while
  enabled, emits chord outputs as scan codes, releases held chords when Caps is
  released first, and never alters Fn-layer records.
- Physical-key test on the live desktop is the one thing not automated here;
  the UI flow is Advanced -> select key -> Caps + key (independent chords).

### Test suite
- `cargo test`: all suites pass (40 lib tests + integration suites, 0 failures).
- Release `mchose-ui.exe` rebuilt successfully.

