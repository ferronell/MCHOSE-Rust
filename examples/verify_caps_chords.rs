//! End-to-end Caps chord smoke test, driven entirely by injected scan codes.
//!
//! The real hook cannot distinguish physical from injected input except by the
//! injected flag, so this example exercises the state machine + scan-code
//! emission path with the hook disabled and asserts the exact output events.
//! For a live physical-key test, use the UI and type into a text editor.

use mchose::caps_chords::{CapsSettings, ChordOutput, ChordState, HookEvent};
use mchose::hid_usage::{usage_to_vk, vk_to_usage};

fn main() {
    // The exact user scenario: 1 stays 1, Fn+1 stays F1 (a different key event
    // that this state machine never sees), Caps+1 emits Numpad 6.
    let mut settings = CapsSettings::default();
    settings.set_output(1, 0x1e, Some(ChordOutput::Key(0x5e)));
    let mut state = ChordState::default();

    // Plain 1 without Caps is untouched.
    assert_eq!(state.key(1, 0x1e, true, false, &settings), HookEvent::None);
    assert_eq!(state.key(1, 0x1e, false, false, &settings), HookEvent::None);

    // Caps+1 produces exactly one Numpad 6 press/release pair.
    assert_eq!(state.caps(true, false), HookEvent::None);
    assert_eq!(
        state.key(1, 0x1e, true, false, &settings),
        HookEvent::Replace(ChordOutput::Key(0x5e), true)
    );
    assert_eq!(
        state.key(1, 0x1e, false, false, &settings),
        HookEvent::Replace(ChordOutput::Key(0x5e), false)
    );
    assert_eq!(
        state.caps(false, false),
        HookEvent::None,
        "chord must not toggle CapsLock"
    );

    // Fn+1 is the Fn key (usage 0x32 vendor record on board, not a HID usage)
    // plus F1. Neither event is a Caps chord, so nothing is swallowed.
    assert_eq!(state.key(1, 0x3a, true, false, &settings), HookEvent::None);

    // The translation path for Numpad 6: HID 0x5e -> VK_NUMPAD6 -> scancode.
    assert_eq!(usage_to_vk(0x5e), Some(0x66));
    assert_eq!(vk_to_usage(0x66), Some(0x5e));

    // Caps tap still toggles CapsLock exactly once.
    state.caps(true, false);
    assert_eq!(state.caps(false, false), HookEvent::CapsTap);

    println!("plain 1: passthrough OK");
    println!("Caps+1 -> Numpad 6: one press + one release, no CapsLock toggle");
    println!("Fn+1: untouched by the chord state machine");
    println!("Caps tap: one CapsLock toggle");
    println!("HID 0x5e <-> VK_NUMPAD6 translation OK");
}
