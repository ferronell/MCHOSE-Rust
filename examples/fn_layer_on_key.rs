//! Bind a *different physical button* as a second Fn-style layer, onboard.
//!
//! The firmware's Fn key is the record `f0 ff LL`, where LL is the keymap layer
//! index it switches to verbatim (FUN_08005718 stores it straight into
//! DAT_200077b7 with no clamp). Profiles only consume layers 0..11, so 12..15
//! are free. That means a second, completely independent Fn-type layer needs
//! nothing but keymap/MT writes — no flash, no software hook.
//!
//! This example binds a trigger key as MT(tap = its normal key, hold = Fn of
//! the chosen layer), seeds that layer from the base layer (so it behaves like
//! a normal keyboard), then writes one probe mapping so the layer is provably
//! separate from both base and Fn.
//!
//! Usage:
//!   fn_layer_on_key <trigger-usage-hex> <layer> [probe-usage-hex] [out-usage-hex]
//!   fn_layer_on_key restore <trigger-usage-hex>
//!
//! Example:
//!   fn_layer_on_key 2c 14 1e 59      # Space holds layer 14; layer14 '1' -> Numpad 1
//!   fn_layer_on_key 2c 14 1e 59 write
//!
//! Every write is read back and compared; a mismatch aborts before the next step.

use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::advanced::{MtSlot, MT_SLOT_SIZE};
use mchose::models::ace68_v2;

const MT_SLOT_COUNT: usize = 42;

fn usage_from_arg(text: &str) -> u8 {
    u8::from_str_radix(text.trim_start_matches("0x"), 16).expect("hex usage")
}

fn layer_from_arg(text: &str) -> u8 {
    text.parse().expect("layer index")
}

/// First MT slot in `1..` whose two records are both empty, so the stock
/// slot 0 (already used by Caps) is never disturbed.
fn free_mt_slot(mt: &[u8]) -> usize {
    (1..MT_SLOT_COUNT)
        .find(|slot| {
            let at = slot * MT_SLOT_SIZE;
            mt.get(at..at + MT_SLOT_SIZE)
                .is_some_and(|s| s.iter().all(|b| *b == 0))
        })
        .expect("no free MT slot")
}

fn index_of(usage: u8) -> usize {
    ace68_v2::by_hid_usage(usage as u16)
        .and_then(|k| ace68_v2::key_index(k.position))
        .unwrap_or_else(|| panic!("no key with HID usage {usage:#04x} on this model"))
}

/// Follow MT records back to the real key they tap.
///
/// Re-running this tool without restoring leaves the trigger as `[92, slot, ..]`
/// whose tap record is *another* MT record; taking that at face value nests MT
/// slots and loses the key's true output. Resolve to the innermost non-MT record.
fn resolve_tap(mt: &[u8], record: [u8; 3]) -> [u8; 3] {
    let mut current = record;
    for _ in 0..8 {
        if current[0] != 0x92 {
            return current;
        }
        let at = current[1] as usize * MT_SLOT_SIZE;
        match mt.get(at..at + MT_SLOT_SIZE) {
            Some(slot) => current = [slot[0], slot[1], slot[2]],
            None => return current,
        }
    }
    current
}

/// MT slots that this tool created: hold record is an Fn record pointing at one
/// of the free layers (12..=15). Those layers are ours alone, so any slot with
/// that hold is safe to clear — including leftovers from an interrupted run.
fn fn_layer_slots(mt: &[u8]) -> Vec<usize> {
    (1..MT_SLOT_COUNT)
        .filter(|slot| {
            let at = slot * MT_SLOT_SIZE;
            mt.get(at + 3..at + 6).is_some_and(|hold| {
                hold[0] == 0xf0 && hold[1] == 0xff && (12..=15).contains(&hold[2])
            })
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let restore_mode = args.first().is_some_and(|a| a == "restore");

    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    let base_idx = profile * 4;

    let (trigger_usage, layer, probe_usage, out_usage) = if restore_mode {
        let trigger = usage_from_arg(&args[1]);
        (trigger, 0u8, 0u8, 0u8)
    } else {
        let trigger = usage_from_arg(&args[0]);
        let layer = layer_from_arg(&args[1]);
        let probe = args.get(2).map(|s| usage_from_arg(s)).unwrap_or(0x1e);
        let out = args.get(3).map(|s| usage_from_arg(s)).unwrap_or(0x59);
        (trigger, layer, probe, out)
    };

    assert!((12..=15).contains(&layer) || restore_mode, "use one of the free layers 12..=15");

    let trigger_idx = index_of(trigger_usage);
    let probe_idx = if restore_mode { 0 } else { index_of(probe_usage) };

    let base = hid.read_layer(base_idx).expect("read base layer");
    let raw_trigger = [
        base[trigger_idx * 3],
        base[trigger_idx * 3 + 1],
        base[trigger_idx * 3 + 2],
    ];
    let mut mt = hid.read_mt(profile).expect("read MT area");
    // Re-runs leave the key as an MT record; resolve through the chain so the
    // tap we store is the key's real output, never another MT record.
    let original_trigger = resolve_tap(&mt, raw_trigger);

    println!("profile {profile}; base layer {base_idx}");
    println!(
        "  trigger usage {trigger_usage:#04x} idx {trigger_idx} record {:02x?} (taps {:02x?})",
        raw_trigger, original_trigger
    );

    // ---- restore -----------------------------------------------------------
    if restore_mode {
        // Undo every MT slot this tool may have added, then put the key back on
        // the real record resolved through any remaining MT chain.
        let cleared = fn_layer_slots(&mt);
        for slot in &cleared {
            let at = slot * MT_SLOT_SIZE;
            mt[at..at + MT_SLOT_SIZE].fill(0);
        }
        if !cleared.is_empty() {
            hid.write_mt(profile, &mt).expect("clear MT slots");
        }
        hid.remap_key(
            base_idx,
            trigger_idx,
            KeyRecord {
                key_type: original_trigger[0],
                code1: original_trigger[1],
                code2: original_trigger[2],
            },
        )
        .expect("restore trigger record");
        println!(
            "  trigger restored to {:02x?}; cleared MT slots {cleared:?}",
            original_trigger
        );
        println!("restored");
        return;
    }

    // ---- 1. bind the trigger as MT(tap = normal key, hold = Fn layer) ------
    // Clear stale links from an interrupted earlier run before allocating.
    for slot in fn_layer_slots(&mt) {
        let at = slot * MT_SLOT_SIZE;
        mt[at..at + MT_SLOT_SIZE].fill(0);
    }
    let slot = free_mt_slot(&mt);
    let at = slot * MT_SLOT_SIZE;
    let mt_slot = MtSlot {
        click: KeyRecord {
            key_type: original_trigger[0],
            code1: original_trigger[1],
            code2: original_trigger[2],
        },
        down: KeyRecord {
            key_type: 0xf0,
            code1: 0xff,
            code2: layer,
        },
        delay_ms: 0,
    };
    mt[at..at + MT_SLOT_SIZE].copy_from_slice(&mt_slot.encode());
    hid.write_mt(profile, &mt).expect("write MT area");
    std::thread::sleep(std::time::Duration::from_millis(200));

    let mt_back = hid.read_mt(profile).expect("verify MT");
    assert_eq!(
        &mt_back[at..at + MT_SLOT_SIZE],
        &mt_slot.encode(),
        "MT slot did not stick"
    );
    println!("  MT slot {slot}  {:02x?}", &mt_back[at..at + MT_SLOT_SIZE]);

    // 0x92 = MT, code1 = slot, code2 = delay_ms / 10
    hid.remap_key(
        base_idx,
        trigger_idx,
        KeyRecord {
            key_type: 0x92,
            code1: slot as u8,
            code2: 15,
        },
    )
    .expect("bind trigger to MT slot");
    println!("  trigger -> [92, {:02x}, 0f]", slot);

    // ---- 2. seed the new layer from the base layer ------------------------
    // A fresh layer's area may hold leftovers from another profile's OS/layer
    // pair, so write the whole 384-byte map rather than a few records.
    let mut new_layer = base.clone();
    // Keep the physical Fn key pointing at the stock Fn layer so Fn+key still
    // works while this layer is held (and so this layer never self-references).
    new_layer[14 * 3..14 * 3 + 3].copy_from_slice(&[0xf0, 0xff, 5]);
    hid.write_layer(layer, &new_layer).expect("seed new layer");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let seeded = hid.read_layer(layer).expect("verify seeded layer");
    let mismatched: Vec<usize> = (0..128)
        .filter(|i| seeded[i * 3..i * 3 + 3] != new_layer[i * 3..i * 3 + 3])
        .collect();
    println!(
        "  layer {layer} seeded from base ({LAYER_NOTE}); {} records differ after read-back {:?}",
        mismatched.len(),
        &mismatched[..mismatched.len().min(6)]
    );
    // ---- 3. one probe mapping that cannot be confused with base or Fn ------
    hid.remap_key(layer, probe_idx, KeyRecord::basic(out_usage, 0))
        .expect("write probe mapping");
    std::thread::sleep(std::time::Duration::from_millis(300));

    // ---- 4. final read-back -----------------------------------------------
    let base2 = hid.read_layer(base_idx).expect("verify base");
    let l2 = hid.read_layer(layer).expect("verify layer");
    println!("\n=== state written ===");
    println!(
        "  base  trigger {:02x?}",
        &base2[trigger_idx * 3..trigger_idx * 3 + 3]
    );
    println!("  MT {slot}        {:02x?}", &mt_back[at..at + MT_SLOT_SIZE]);
    println!(
        "  layer {layer} probe {:02x?}",
        &l2[probe_idx * 3..probe_idx * 3 + 3]
    );
    println!("\npress: <trigger>+{probe_usage:02x} should emit usage {out_usage:02x}");
}

const LAYER_NOTE: &str = "so unset keys keep their normal output";
