//! Onboard macro area for the ACE68 V2-III (`0x0c` read / `0x0d` write).
//!
//! Decoded from the vendor WebHID bundle (`re/1266-*.js`, modules `14905`,
//! `80929`, `91972`, `49486`, `82398`):
//!
//! - This board (deviceType 210, multi-profile, not order-profile) uses
//!   `{size: 2048, shared: false}` → one 2048-byte macro area per profile,
//!   addressed as `profile * 2048 + offset`.
//! - Area layout:
//!   - `[0..32)`   sixteen little-endian u16 body offsets, one per slot.
//!   - `[32..64)`  header: `81 7e`, sixteen per-slot `type` bytes,
//!                 `4d 43` ("MC"), u16 LE cloud-info offset (= 64 + body len).
//!   - `[64..)`    macro bodies. The first 4 bytes are always the shared empty
//!                 terminator `00 00 80 00`. Identical action lists share one
//!                 offset (the vendor dedupes by serialised content).
//!   - `[cloud .. cloud+96)` sixteen 6-byte cloud-info records, all zero for
//!                 local macros.
//! - Each action record is 4 bytes `[delay_lo, delay_hi, flags, code]`:
//!   `flags` bit7 = last record of the macro, bit6 = press (vs release),
//!   bits0..5 = 2 normal key / 1 modifier / 3 mouse button / 0 delay-only.
//!   `code` is the HID usage, or `1 << (usage - 224)` for a modifier.
//!   Delays below `MIN_DELAY_MS` are stored as `MIN_DELAY_MS - 1` and dropped
//!   when decoding, which is how the firmware says "no delay".

use crate::ace68::KeyRecord;
use thiserror::Error;

pub const MACRO_SLOT_COUNT: usize = 16;
pub const MACRO_AREA_SIZE: usize = 2048;
pub const HEADER_SIZE: usize = 64;
pub const CLOUD_INFO_SIZE: usize = 6;
/// Vendor `FL` constant: delays shorter than this are not representable.
pub const MIN_DELAY_MS: u16 = 5;
/// Keymap record type that binds a macro slot to a physical key.
pub const KEY_TYPE_MACRO: u8 = 0x21;

const FLAG_END: u8 = 0x80;
const FLAG_DOWN: u8 = 0x40;
const ACTION_MODIFIER: u8 = 1;
const ACTION_KEY: u8 = 2;
const ACTION_MOUSE: u8 = 3;

/// One macro step. `Delay` is the wait *after* the preceding event; the wire
/// format stores the delay and the event in the same 4-byte record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroAction {
    /// Wait this many milliseconds (values below 5 are not stored).
    Delay(u16),
    /// Press or release a keyboard-page key, with optional modifier bits.
    Key {
        usage: u8,
        modifiers: u8,
        down: bool,
    },
    /// Press or release a modifier (HID usage 224..=231).
    Modifier { usage: u8, down: bool },
    /// Press or release a mouse button.
    Mouse { button: u8, down: bool },
}

/// How the firmware replays a macro.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MacroKind {
    /// Play once per press.
    #[default]
    OneShot = 0,
    /// Repeat while the key is held.
    HoldLoop = 1,
    /// Each press starts/stops the loop.
    Toggle = 2,
}

impl MacroKind {
    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::HoldLoop,
            2 => Self::Toggle,
            _ => Self::OneShot,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::OneShot => "Play once",
            Self::HoldLoop => "Repeat while held",
            Self::Toggle => "Toggle on/off",
        }
    }
}

/// One of the sixteen onboard macro slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroSlot {
    /// Display name (UI-side only; the vendor stores names in a separate
    /// custom-param JSON block, not in this area).
    pub name: String,
    pub kind: MacroKind,
    pub actions: Vec<MacroAction>,
}

impl Default for MacroSlot {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: MacroKind::OneShot,
            actions: Vec::new(),
        }
    }
}

impl MacroSlot {
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }
    /// The keymap record that binds this macro to a key.
    pub fn binding(&self, slot: usize) -> [u8; 3] {
        [KEY_TYPE_MACRO, slot as u8, self.kind as u8]
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MacroError {
    #[error("macro slot {0} is out of range 0..16")]
    SlotIndex(usize),
    #[error("macro area is {0} bytes; expected {MACRO_AREA_SIZE}")]
    AreaLength(usize),
    #[error("macro bodies need {needed} bytes but only {available} remain")]
    Overflow { needed: usize, available: usize },
    #[error("modifier usage {0} is outside 224..=231")]
    ModifierUsage(u8),
}

fn le16(bytes: [u8; 2]) -> u16 {
    u16::from_le_bytes(bytes)
}
fn le16_bytes(value: u16) -> [u8; 2] {
    value.to_le_bytes()
}

/// Encode one action plus its trailing delay into a 4-byte record.
fn encode_record(action: Option<MacroAction>, delay_ms: u16, is_end: bool) -> [u8; 4] {
    // A pure delay record stores the delay verbatim (vendor `en`); a record
    // carrying an event uses 4 as the "no wait" marker.
    let delay = match action {
        None if is_end && delay_ms == 0 => 0,
        _ if delay_ms < MIN_DELAY_MS => MIN_DELAY_MS - 1,
        _ => delay_ms,
    };
    let [lo, hi] = le16_bytes(delay);
    let mut flags = if is_end { FLAG_END } else { 0 };
    let mut code = 0u8;
    match action {
        None => {}
        Some(MacroAction::Delay(_)) => {}
        Some(MacroAction::Key {
            usage,
            modifiers,
            down,
        }) => {
            if down {
                flags |= FLAG_DOWN;
            }
            if (224..=231).contains(&usage) && modifiers == 0 {
                flags |= ACTION_MODIFIER;
                code = 1 << (usage - 224);
            } else {
                flags |= ACTION_KEY;
                code = usage;
            }
        }
        Some(MacroAction::Modifier { usage, down }) => {
            if down {
                flags |= FLAG_DOWN;
            }
            flags |= ACTION_MODIFIER;
            code = if (224..=231).contains(&usage) {
                1 << (usage - 224)
            } else {
                0
            };
        }
        Some(MacroAction::Mouse { button, down }) => {
            if down {
                flags |= FLAG_DOWN;
            }
            flags |= ACTION_MOUSE;
            code = button;
        }
    }
    [lo, hi, flags, code]
}

/// Decode a 4-byte record into `(delay_ms, action, is_end)`.
/// `delay_ms` is `None` when the record carries the "no delay" marker.
fn decode_record(bytes: &[u8]) -> Option<(Option<u16>, Option<MacroAction>, bool)> {
    if bytes.len() < 4 {
        return None;
    }
    let delay = le16([bytes[0], bytes[1]]);
    let delay = (delay >= MIN_DELAY_MS).then_some(delay);
    let flags = bytes[2];
    let is_end = flags & FLAG_END != 0;
    let down = flags & FLAG_DOWN != 0;
    let code = bytes[3];
    let action = match flags & 0x3f {
        0 => None,
        ACTION_MOUSE => Some(MacroAction::Mouse { button: code, down }),
        ACTION_KEY => (code > 0).then_some(MacroAction::Key {
            usage: code,
            modifiers: 0,
            down,
        }),
        ACTION_MODIFIER => {
            let bit = code.trailing_zeros();
            (code > 0 && code.count_ones() == 1 && bit < 8).then_some(MacroAction::Modifier {
                usage: 224 + bit as u8,
                down,
            })
        }
        _ => None,
    };
    Some((delay, action, is_end))
}

/// Serialise a slot's actions into the firmware's 4-byte records.
///
/// Mirrors the vendor's `en()`: an action is paired with the delay that
/// follows it, a trailing delay becomes its own record, and a delay shorter
/// than 5 ms is dropped rather than stored.
pub fn encode_actions(actions: &[MacroAction]) -> Vec<u8> {
    let mut out = Vec::new();
    if actions.is_empty() {
        out.extend_from_slice(&encode_record(None, 0, true));
        return out;
    }
    // Drop events the firmware would discard on read-back anyway.
    let events: Vec<MacroAction> = actions
        .iter()
        .copied()
        .filter(|a| match a {
            MacroAction::Delay(ms) => *ms >= MIN_DELAY_MS,
            MacroAction::Key { usage, .. } => *usage > 0,
            MacroAction::Modifier { usage, .. } => (224..=231).contains(usage),
            MacroAction::Mouse { button, .. } => *button > 0,
        })
        .collect();
    if events.is_empty() {
        out.extend_from_slice(&encode_record(None, 0, true));
        return out;
    }
    let mut i = 0usize;
    while i < events.len() {
        match events[i] {
            MacroAction::Delay(ms) => {
                let is_end = i + 1 == events.len();
                out.extend_from_slice(&encode_record(None, ms, is_end));
                i += 1;
            }
            action => {
                let trailing = match events.get(i + 1) {
                    Some(MacroAction::Delay(ms)) => Some(*ms),
                    _ => None,
                };
                let is_end = i + 1 == events.len() || (trailing.is_some() && i + 2 == events.len());
                out.extend_from_slice(&encode_record(Some(action), trailing.unwrap_or(0), is_end));
                i += 1 + usize::from(trailing.is_some());
            }
        }
    }
    out
}

/// Parse a macro body starting at `area[offset]`, stopping at the end flag.
///
/// Vendor `ea()` emits `[action, time]` per record, so a record's delay field
/// is the wait *before the next* event. The last record's delay is dropped by
/// the vendor's normaliser for one-shot macros, and a delay attached to a
/// delay-only record is a wait in its own right.
pub fn decode_actions(area: &[u8], offset: usize) -> Vec<MacroAction> {
    let mut out: Vec<MacroAction> = Vec::new();
    let mut at = offset;
    while at + 4 <= area.len() {
        let Some((delay, action, is_end)) = decode_record(&area[at..at + 4]) else {
            break;
        };
        if let Some(action) = action {
            out.push(action);
        }
        // A delay on the closing record only marks "no further wait"; on any
        // earlier record it separates this event from the next one.
        if let Some(ms) = delay
            && !is_end
        {
            out.push(MacroAction::Delay(ms));
        }
        at += 4;
        if is_end {
            break;
        }
    }
    out
}

/// Build the full 2048-byte macro area for sixteen slots.
///
/// Bodies start at 64 with the shared empty terminator; equal action lists are
/// deduped onto one offset, exactly like the vendor's `X()` packer.
pub fn pack_area(slots: &[MacroSlot]) -> Result<Vec<u8>, MacroError> {
    if slots.len() != MACRO_SLOT_COUNT {
        return Err(MacroError::SlotIndex(slots.len()));
    }
    let mut offsets = [0u16; MACRO_SLOT_COUNT];
    let mut bodies: Vec<u8> = encode_actions(&[]);
    let mut seen: Vec<(Vec<MacroAction>, u16)> = vec![(Vec::new(), HEADER_SIZE as u16)];

    for (index, slot) in slots.iter().enumerate() {
        let encoded = encode_actions(&slot.actions);
        if let Some((_, at)) = seen.iter().find(|(actions, _)| *actions == slot.actions) {
            offsets[index] = *at;
            continue;
        }
        let at = (HEADER_SIZE + bodies.len()) as u16;
        bodies.extend_from_slice(&encoded);
        offsets[index] = at;
        seen.push((slot.actions.clone(), at));
    }

    let cloud_offset = (HEADER_SIZE + bodies.len()) as u16;
    let total = cloud_offset as usize + MACRO_SLOT_COUNT * CLOUD_INFO_SIZE;
    if total > MACRO_AREA_SIZE {
        return Err(MacroError::Overflow {
            needed: total,
            available: MACRO_AREA_SIZE,
        });
    }

    let mut area = vec![0u8; MACRO_AREA_SIZE];
    for (index, offset) in offsets.iter().enumerate() {
        area[2 * index..2 * index + 2].copy_from_slice(&le16_bytes(*offset));
    }
    area[32] = 0x81;
    area[33] = 0x7e;
    for (index, slot) in slots.iter().enumerate() {
        area[34 + index] = slot.kind as u8;
    }
    area[34 + MACRO_SLOT_COUNT] = 0x4d; // 'M'
    area[34 + MACRO_SLOT_COUNT + 1] = 0x43; // 'C'
    area[52..54].copy_from_slice(&le16_bytes(cloud_offset));
    area[HEADER_SIZE..HEADER_SIZE + bodies.len()].copy_from_slice(&bodies);
    Ok(area)
}

/// Parse a 2048-byte macro area back into sixteen slots.
pub fn parse_area(area: &[u8]) -> Result<Vec<MacroSlot>, MacroError> {
    if area.len() != MACRO_AREA_SIZE {
        return Err(MacroError::AreaLength(area.len()));
    }
    let typed_header = area[32] == 0x81 && area[33] == 0x7e;
    let mut slots = Vec::with_capacity(MACRO_SLOT_COUNT);
    for index in 0..MACRO_SLOT_COUNT {
        let offset = le16([area[2 * index], area[2 * index + 1]]) as usize;
        let kind = if typed_header {
            MacroKind::from_u8(area[34 + index])
        } else {
            MacroKind::OneShot
        };
        let actions = if offset >= HEADER_SIZE && offset + 4 <= area.len() {
            decode_actions(area, offset)
        } else {
            Vec::new()
        };
        slots.push(MacroSlot {
            name: String::new(),
            kind,
            actions,
        });
    }
    Ok(slots)
}

/// Convert a macro action to the keymap record the MT editor works with.
/// Only used for display: a macro referenced from MT is `[0x21, slot, kind]`.
pub fn macro_record(slot: usize, kind: MacroKind) -> KeyRecord {
    KeyRecord {
        key_type: KEY_TYPE_MACRO,
        code1: slot as u8,
        code2: kind as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(usage: u8, down: bool) -> MacroAction {
        MacroAction::Key {
            usage,
            modifiers: 0,
            down,
        }
    }

    #[test]
    fn empty_slot_is_the_shared_terminator() {
        // `en([])` = `[0,0,128,0]`; the delay bytes are the 4 ms "none" marker.
        assert_eq!(encode_actions(&[]), vec![0x00, 0x00, 0x80, 0x00]);
    }

    #[test]
    fn a_key_press_release_pair_is_two_records() {
        let bytes = encode_actions(&[key(4, true), MacroAction::Delay(20), key(4, false)]);
        assert_eq!(bytes.len(), 8);
        // The 20 ms delay rides on the key-down record (vendor `eo([action, time])`).
        assert_eq!(&bytes[0..4], &[20, 0, FLAG_DOWN | ACTION_KEY, 4]);
        assert_eq!(&bytes[4..8], &[4, 0, FLAG_END | ACTION_KEY, 4]);
    }

    #[test]
    fn a_trailing_delay_is_the_closing_records_marker() {
        // Vendor `en()` merges the last action with a trailing delay into one
        // end-flagged record, and the reader drops that final wait.
        let bytes = encode_actions(&[key(4, true), key(4, false), MacroAction::Delay(50)]);
        assert_eq!(bytes.len(), 8);
        assert_eq!(&bytes[4..8], &[50, 0, FLAG_END | ACTION_KEY, 4]);
        let mut area = bytes.clone();
        area.resize(64, 0);
        assert_eq!(decode_actions(&area, 0), vec![key(4, true), key(4, false)]);
    }

    #[test]
    fn modifiers_use_the_bitmask_form() {
        let bytes = encode_actions(&[MacroAction::Modifier {
            usage: 225,
            down: true,
        }]);
        assert_eq!(bytes, vec![4, 0, FLAG_END | FLAG_DOWN | ACTION_MODIFIER, 2]);
    }

    #[test]
    fn short_delays_are_dropped() {
        let bytes = encode_actions(&[key(4, true), MacroAction::Delay(2), key(4, false)]);
        assert_eq!(bytes.len(), 8);
        assert_eq!(le16([bytes[0], bytes[1]]), 4);
    }

    #[test]
    fn area_round_trip_preserves_actions_and_kinds() {
        let mut slots = vec![MacroSlot::default(); MACRO_SLOT_COUNT];
        slots[0] = MacroSlot {
            name: "hello".into(),
            kind: MacroKind::OneShot,
            actions: vec![
                key(11, true),
                key(11, false),
                key(8, true),
                key(8, false),
                key(15, true),
                key(15, false),
                key(15, true),
                key(15, false),
                key(18, true),
                key(18, false),
            ],
        };
        slots[1] = MacroSlot {
            name: "numpad6".into(),
            kind: MacroKind::HoldLoop,
            actions: vec![key(94, true), MacroAction::Delay(30), key(94, false)],
        };
        slots[2] = MacroSlot {
            name: "ctrlc".into(),
            kind: MacroKind::Toggle,
            actions: vec![
                MacroAction::Modifier {
                    usage: 224,
                    down: true,
                },
                key(6, true),
                key(6, false),
                MacroAction::Modifier {
                    usage: 224,
                    down: false,
                },
            ],
        };
        let area = pack_area(&slots).unwrap();
        assert_eq!(area.len(), MACRO_AREA_SIZE);
        assert_eq!(&area[32..34], &[0x81, 0x7e]);
        assert_eq!(&area[50..52], &[0x4d, 0x43]);
        let parsed = parse_area(&area).unwrap();
        for (a, b) in slots.iter().zip(parsed.iter()) {
            assert_eq!(a.actions, b.actions, "actions differ");
            assert_eq!(a.kind, b.kind, "kind differs");
        }
    }

    #[test]
    fn identical_macros_share_one_body() {
        let mut slots = vec![MacroSlot::default(); MACRO_SLOT_COUNT];
        slots[3].actions = vec![key(4, true), key(4, false)];
        slots[7].actions = slots[3].actions.clone();
        let area = pack_area(&slots).unwrap();
        let at3 = le16([area[6], area[7]]);
        let at7 = le16([area[14], area[15]]);
        assert_eq!(at3, at7);
        // Empty slots all point at the shared terminator at 64.
        assert_eq!(le16([area[0], area[1]]), 64);
    }

    #[test]
    fn a_zeroed_area_parses_as_sixteen_empty_slots() {
        let area = vec![0u8; MACRO_AREA_SIZE];
        let slots = parse_area(&area).unwrap();
        assert_eq!(slots.len(), MACRO_SLOT_COUNT);
        assert!(slots.iter().all(MacroSlot::is_empty));
    }

    #[test]
    fn numpad6_macro_decodes_back_to_keypad_6() {
        let mut slots = vec![MacroSlot::default(); MACRO_SLOT_COUNT];
        slots[0].actions = vec![key(0x5e, true), key(0x5e, false)];
        let area = pack_area(&slots).unwrap();
        let parsed = parse_area(&area).unwrap();
        assert_eq!(parsed[0].actions, vec![key(0x5e, true), key(0x5e, false)]);
        assert_eq!(slots[0].binding(0), [0x21, 0, 0]);
    }
}
