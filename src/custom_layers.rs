//! Second-Fn-style layers: binding a trigger key to keymap layers 12–15.
//!
//! The firmware's Fn key is the record `f0 ff LL`, and `FUN_08005718` stores
//! `LL` straight into the layer register with no clamp. Profiles only consume
//! layers 0–11 (`profile*4 + os*2 + kind`), so 12–15 are free. Binding a key as
//! MT(tap = its own key, hold = `f0 ff 12..15`) therefore yields a second,
//! fully independent Fn layer that lives in the board's flash and needs no
//! software at runtime.
//!
//! Everything here is pure: it edits the 384-byte keymap area and the 256-byte
//! MT area in memory so the GUI can stage changes and commit them on Apply.

use crate::ace68::{KeyRecord, LAYER_SIZE, MAX_KEY_COUNT};
use crate::advanced::{MtSlot, MT_AREA_SIZE, MT_SLOT_SIZE};

/// First free keymap layer the firmware does not assign to a profile.
pub const CUSTOM_LAYER_MIN: u8 = 12;
/// Last free keymap layer.
pub const CUSTOM_LAYER_MAX: u8 = 15;
/// Keymap record index of the physical Fn key on the base layer.
pub const FN_RECORD_INDEX: usize = 14;
/// The stock Fn layer a custom layer inherits `Fn+key` from.
pub const STOCK_FN_LAYER: u8 = 5;
/// MT slots in the per-profile area.
pub const MT_SLOTS: usize = MT_AREA_SIZE / MT_SLOT_SIZE;
/// Hold delay used when a key is freshly bound (ms).
pub const DEFAULT_HOLD_MS: u16 = 150;

/// A key bound to hold a custom layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HoldBinding {
    /// Keymap record index of the physical trigger key on the base layer.
    pub trigger_index: usize,
    /// MT slot that carries tap + hold.
    pub slot: u8,
    /// Custom keymap layer 12–15 this key holds.
    pub layer: u8,
    /// What a tap of the trigger emits (the key's real, non-MT output).
    pub tap: [u8; 3],
    /// Hold delay in milliseconds.
    pub delay_ms: u16,
}

impl HoldBinding {
    /// Custom slot number 0–3, i.e. "Custom A"–"Custom D".
    pub fn custom_slot(self) -> u8 {
        self.layer - CUSTOM_LAYER_MIN
    }
}

/// True when a record is the firmware's "hold this keymap layer" marker.
pub const fn is_layer_hold(record: [u8; 3]) -> bool {
    record[0] == 0xf0 && record[1] == 0xff && record[2] >= CUSTOM_LAYER_MIN && record[2] <= CUSTOM_LAYER_MAX
}

/// True when a record is a vendor Fn-style record at all (`f0 ff LL`).
pub const fn is_fn_record(record: [u8; 3]) -> bool {
    record[0] == 0xf0 && record[1] == 0xff
}

fn record_at(area: &[u8], index: usize) -> Option<[u8; 3]> {
    let at = index * 3;
    area.get(at..at + 3).map(|r| [r[0], r[1], r[2]])
}

fn set_record(area: &mut [u8], index: usize, record: [u8; 3]) -> bool {
    let at = index * 3;
    match area.get_mut(at..at + 3) {
        Some(slot) => {
            slot.copy_from_slice(&record);
            true
        }
        None => false,
    }
}

fn mt_slot(mt: &[u8], slot: usize) -> Option<[u8; MT_SLOT_SIZE]> {
    let at = slot * MT_SLOT_SIZE;
    mt.get(at..at + MT_SLOT_SIZE)
        .map(|b| [b[0], b[1], b[2], b[3], b[4], b[5]])
}

fn set_mt_slot(mt: &mut [u8], slot: usize, bytes: [u8; MT_SLOT_SIZE]) -> bool {
    let at = slot * MT_SLOT_SIZE;
    match mt.get_mut(at..at + MT_SLOT_SIZE) {
        Some(slot) => {
            slot.copy_from_slice(&bytes);
            true
        }
        None => false,
    }
}

/// Follow an MT record's tap through the MT chain to the key's real output.
///
/// Re-binding a key that already holds a layer would otherwise store another
/// MT record as the new tap, nesting and corrupting the key.
pub fn resolve_tap(mt: &[u8], record: [u8; 3]) -> [u8; 3] {
    let mut current = record;
    for _ in 0..8 {
        if current[0] != crate::advanced::KEY_TYPE_MT {
            return current;
        }
        match mt_slot(mt, current[1] as usize) {
            Some(slot) => current = [slot[0], slot[1], slot[2]],
            None => return current,
        }
    }
    current
}

/// Every MT slot whose *hold* points at a custom layer.
pub fn hold_slots(mt: &[u8]) -> Vec<usize> {
    (0..MT_SLOTS)
        .filter(|slot| {
            mt_slot(mt, *slot).is_some_and(|s| is_layer_hold([s[3], s[4], s[5]]))
        })
        .collect()
}

/// The first completely empty MT slot at or after 1.
///
/// Slot 0 is skipped because the board ships CapsLock there; a bind that needs
/// a new slot must never take it away from a key it is not rebinding.
pub fn free_slot(mt: &[u8]) -> Option<usize> {
    (1..MT_SLOTS)
        .find(|slot| mt_slot(mt, *slot).is_some_and(|s| s.iter().all(|b| *b == 0)))
}

/// Every trigger on this base layer that holds a custom layer.
pub fn bindings(base: &[u8], mt: &[u8]) -> Vec<HoldBinding> {
    let mut out = Vec::new();
    for index in 0..MAX_KEY_COUNT {
        let Some(record) = record_at(base, index) else {
            continue;
        };
        if record[0] != crate::advanced::KEY_TYPE_MT {
            continue;
        }
        let slot = record[1] as usize;
        let Some(bytes) = mt_slot(mt, slot) else {
            continue;
        };
        let hold = [bytes[3], bytes[4], bytes[5]];
        if !is_layer_hold(hold) {
            continue;
        }
        out.push(HoldBinding {
            trigger_index: index,
            slot: record[1],
            layer: hold[2],
            tap: [bytes[0], bytes[1], bytes[2]],
            delay_ms: record[2] as u16 * 10,
        });
    }
    out
}

/// Bind `trigger_index` so holding it selects `layer` and tapping emits the
/// key's real output. Edits both buffers in place; nothing is written here.
///
/// Idempotent: re-binding the same trigger to the same layer is a no-op, and
/// re-binding to a different custom layer reuses the existing MT slot instead
/// of allocating a second one.
pub fn bind(
    base: &mut [u8],
    mt: &mut [u8],
    trigger_index: usize,
    layer: u8,
    delay_ms: u16,
) -> Result<HoldBinding, String> {
    if trigger_index >= MAX_KEY_COUNT {
        return Err(format!("record index {trigger_index} is out of range"));
    }
    if !(CUSTOM_LAYER_MIN..=CUSTOM_LAYER_MAX).contains(&layer) {
        return Err(format!(
            "layer {layer} is not a custom layer ({CUSTOM_LAYER_MIN}–{CUSTOM_LAYER_MAX})"
        ));
    }
    let raw = record_at(base, trigger_index).ok_or("base layer is too short")?;
    let tap = resolve_tap(mt, raw);

    // Reuse this key's own MT slot when it already has one, so repeated binds
    // never stack records; only then look for a fresh slot.
    let slot = if raw[0] == crate::advanced::KEY_TYPE_MT
        && mt_slot(mt, raw[1] as usize).is_some()
    {
        raw[1] as usize
    } else {
        free_slot(mt).ok_or("no free MT slot on this profile")?
    };

    let existing_delay_ms = if raw[0] == crate::advanced::KEY_TYPE_MT {
        raw[2] as u16 * 10
    } else {
        0
    };
    let delay_ms = if delay_ms == 0 {
        if existing_delay_ms == 0 {
            DEFAULT_HOLD_MS
        } else {
            existing_delay_ms
        }
    } else {
        delay_ms
    };

    let slot_bytes = MtSlot {
        click: KeyRecord {
            key_type: tap[0],
            code1: tap[1],
            code2: tap[2],
        },
        down: KeyRecord {
            key_type: 0xf0,
            code1: 0xff,
            code2: layer,
        },
        delay_ms,
    }
    .encode();
    if !set_mt_slot(mt, slot, slot_bytes) {
        return Err(format!("MT slot {slot} is outside the area"));
    }
    // 0x92 = MT, code1 = slot, code2 = delay/10
    let bound = [crate::advanced::KEY_TYPE_MT, slot as u8, (delay_ms / 10) as u8];
    if !set_record(base, trigger_index, bound) {
        return Err(format!("record {trigger_index} is outside the base layer"));
    }
    Ok(HoldBinding {
        trigger_index,
        slot: slot as u8,
        layer,
        tap,
        delay_ms,
    })
}

/// Undo a bind: restore the key's real output and clear the MT slot it used.
///
/// Only the trigger's own slot is cleared — never a mass sweep — so a stock
/// binding on another key survives untouched. The slot is cleared only if no
/// *other* base record still points at it: the board ships Caps and Win sharing
/// MT slot 0, so clearing it blindly would silently break the other key.
pub fn unbind(base: &mut [u8], mt: &mut [u8], trigger_index: usize) -> Result<[u8; 3], String> {
    if trigger_index >= MAX_KEY_COUNT {
        return Err(format!("record index {trigger_index} is out of range"));
    }
    let raw = record_at(base, trigger_index).ok_or("base layer is too short")?;
    let real = resolve_tap(mt, raw);
    if raw[0] == crate::advanced::KEY_TYPE_MT {
        let slot = raw[1] as usize;
        let shared = (0..MAX_KEY_COUNT).any(|index| {
            index != trigger_index && record_at(base, index).is_some_and(|r| {
                r[0] == crate::advanced::KEY_TYPE_MT && r[1] as usize == slot
            })
        });
        if !shared && mt_slot(mt, slot).is_some_and(|s| is_layer_hold([s[3], s[4], s[5]])) {
            set_mt_slot(mt, slot, [0u8; MT_SLOT_SIZE]);
        }
    }
    if !set_record(base, trigger_index, real) {
        return Err(format!("record {trigger_index} is outside the base layer"));
    }
    Ok(real)
}

/// Seed a custom layer from `base` so unbound keys keep their normal output.
///
/// The physical Fn key is forced back to the stock Fn layer: a custom layer is
/// selected *while* Fn is a separate key, so without this the layer would point
/// at itself and Fn combinations would break inside it.
pub fn seed(custom: &mut [u8], base: &[u8]) -> bool {
    if custom.len() != LAYER_SIZE || base.len() != LAYER_SIZE {
        return false;
    }
    custom.copy_from_slice(base);
    set_record(custom, FN_RECORD_INDEX, [0xf0, 0xff, STOCK_FN_LAYER])
}

/// Indices where a custom layer differs from the base layer it was seeded from,
/// ignoring the Fn pointer that seeding deliberately rewrites.
pub fn differing_indices(custom: &[u8], base: &[u8]) -> Vec<usize> {
    (0..MAX_KEY_COUNT)
        .filter(|index| {
            *index != FN_RECORD_INDEX && record_at(custom, *index) != record_at(base, *index)
        })
        .collect()
}

/// How many records in a layer are non-empty. Used to tell an untouched free
/// area (which can still hold another profile's leftovers) from a seeded one.
pub fn populated_count(layer: &[u8]) -> usize {
    (0..MAX_KEY_COUNT)
        .filter(|index| record_at(layer, *index).is_some_and(|r| r != [0, 0, 0]))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank_layer() -> Vec<u8> {
        let mut layer = vec![0u8; LAYER_SIZE];
        // A minimal base layer: '1' at record 64 and the Fn key at 14.
        set_record(&mut layer, 64, [0x10, 0x00, 0x1e]);
        set_record(&mut layer, FN_RECORD_INDEX, [0xf0, 0xff, STOCK_FN_LAYER]);
        set_record(&mut layer, 61, [0x10, 0x40, 0x00]); // RAlt, modifier-only
        layer
    }

    fn blank_mt() -> Vec<u8> {
        let mut mt = vec![0u8; MT_AREA_SIZE];
        // The board ships CapsLock as MT slot 0 with hold = layer 13.
        set_mt_slot(
            &mut mt,
            0,
            [0x10, 0x00, 0x39, 0xf0, 0xff, 0x0d],
        );
        mt
    }

    #[test]
    fn binding_a_second_fn_layer_writes_both_areas() {
        let mut base = blank_layer();
        let mut mt = blank_mt();
        let bound = bind(&mut base, &mut mt, 61, 14, 0).expect("bind");
        assert_eq!(bound.slot, 1, "must not steal slot 0 from CapsLock");
        assert_eq!(bound.layer, 14);
        assert_eq!(record_at(&base, 61), Some([0x92, 1, 15]));
        assert_eq!(mt_slot(&mt, 1), Some([0x10, 0x40, 0x00, 0xf0, 0xff, 0x0e]));
        // The stock CapsLock binding is untouched.
        assert_eq!(mt_slot(&mt, 0), Some([0x10, 0x00, 0x39, 0xf0, 0xff, 0x0d]));
    }

    #[test]
    fn rebinding_to_another_layer_reuses_the_slot_and_never_nests() {
        let mut base = blank_layer();
        let mut mt = blank_mt();
        bind(&mut base, &mut mt, 61, 14, 0).expect("first bind");
        let again = bind(&mut base, &mut mt, 61, 12, 0).expect("rebind");
        assert_eq!(again.slot, 1, "same slot reused");
        assert_eq!(again.layer, 12);
        // Tap is still RAlt, not another MT record.
        assert_eq!(again.tap, [0x10, 0x40, 0x00]);
        assert_eq!(hold_slots(&mt), vec![0, 1]);
    }

    #[test]
    fn unbinding_restores_the_real_key_and_only_clears_our_slot() {
        let mut base = blank_layer();
        let mut mt = blank_mt();
        bind(&mut base, &mut mt, 61, 14, 0).expect("bind");
        let restored = unbind(&mut base, &mut mt, 61).expect("unbind");
        assert_eq!(restored, [0x10, 0x40, 0x00]);
        assert_eq!(record_at(&base, 61), Some([0x10, 0x40, 0x00]));
        assert_eq!(mt_slot(&mt, 1), Some([0, 0, 0, 0, 0, 0]));
        assert_eq!(mt_slot(&mt, 0), Some([0x10, 0x00, 0x39, 0xf0, 0xff, 0x0d]));
    }

    #[test]
    fn unbinding_a_key_that_shares_a_slot_leaves_the_slot_alone() {
        // The real board ships Caps (46) and Win (71) both pointing at MT slot 0.
        let mut base = blank_layer();
        let mut mt = blank_mt();
        set_record(&mut base, 46, [0x92, 0x00, 0x0f]);
        set_record(&mut base, 71, [0x92, 0x00, 0x0f]);
        unbind(&mut base, &mut mt, 46).expect("unbind Caps");
        // Caps became its real key, but the shared slot survives for Win.
        assert_eq!(record_at(&base, 46), Some([0x10, 0x00, 0x39]));
        assert_eq!(mt_slot(&mt, 0), Some([0x10, 0x00, 0x39, 0xf0, 0xff, 0x0d]));
        assert_eq!(record_at(&base, 71), Some([0x92, 0x00, 0x0f]));
        // Once Win is unbound too, nothing points at the slot and it is cleared.
        unbind(&mut base, &mut mt, 71).expect("unbind Win");
        assert_eq!(mt_slot(&mt, 0), Some([0, 0, 0, 0, 0, 0]));
    }

    #[test]
    fn bindings_lists_stock_capslock_too() {
        let mut base = blank_layer();
        let mt = blank_mt();
        // Give CapsLock (record 46) the stock MT slot 0 binding.
        set_record(&mut base, 46, [0x92, 0x00, 0x0f]);
        let found = bindings(&base, &mt);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].trigger_index, 46);
        assert_eq!(found[0].layer, 13);
        assert_eq!(found[0].custom_slot(), 1);
    }

    #[test]
    fn seeding_copies_the_base_and_repoints_fn_at_the_stock_layer() {
        let base = blank_layer();
        let mut custom = vec![0xffu8; LAYER_SIZE];
        assert!(seed(&mut custom, &base));
        assert_eq!(record_at(&custom, 64), Some([0x10, 0x00, 0x1e]));
        assert_eq!(
            record_at(&custom, FN_RECORD_INDEX),
            Some([0xf0, 0xff, STOCK_FN_LAYER])
        );
        // Only the Fn pointer differs from the base, and it is ignored.
        assert!(differing_indices(&custom, &base).is_empty());
    }

    #[test]
    fn a_bad_layer_number_is_refused() {
        let mut base = blank_layer();
        let mut mt = blank_mt();
        assert!(bind(&mut base, &mut mt, 61, 5, 0).is_err());
        assert!(bind(&mut base, &mut mt, 61, 16, 0).is_err());
    }

    #[test]
    fn no_free_slot_is_an_error_not_a_silent_overwrite() {
        let mut base = blank_layer();
        let mut mt = vec![0x11u8; MT_AREA_SIZE];
        assert!(bind(&mut base, &mut mt, 61, 14, 0).is_err());
    }
}
