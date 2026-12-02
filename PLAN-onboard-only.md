# Onboard-only decision (supersedes the software Caps-hook approach)

The user explicitly rejected any runtime software dependency. The Windows hook
and Caps chord engine added in Milestone 6 have therefore been removed from the
shipped UI, not merely disabled.

## Firmware limit
- This board exposes four keymaps per profile: Windows base/Fn and macOS base/Fn.
- Caps ships as MT tap-CapsLock / hold-Windows-Fn. Therefore Caps+key and Fn+key
  necessarily share the same Fn-layer record.
- `0x95` is last-key priority, not layer-tap. No third independent Caps layer is
  available in the firmware protocol recovered from the vendor driver.
- Consequently, `1 = 1`, `Fn+1 = F1`, and an independent third `Caps+1` output
  cannot all be stored onboard. The configurator now states this directly.

## What remains fully onboard
- Keys → Windows Fn → select key → assign output → Apply. Both Caps+key and
  Fn+key use that stored binding with the app closed.
- Advanced → Caps + key (onboard) links to that editor and explains the limit.
- All macro saving remains onboard; the ACK-draining fix from Milestone 6 stays.

## Probe restoration
The attempted FN3 alternate-map probe was abandoned without a physical-key
success result. Caps is restored to `[92 00 0f]`, MT slot 0 to
`[10 00 39 32 01 00]`, and the probe MT slot was cleared. Base-layer keys affected
by an earlier full-layer probe restore were repaired to their model defaults.
Macro definitions were preserved. `cargo test` and the release UI build pass.
