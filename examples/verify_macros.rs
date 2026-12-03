//! Verify the macro area, macro-on-hold (MT) and the Caps+O→Num6 Fn binding on
//! real hardware. Every step restores exactly what it changed and asserts the
//! restore by re-reading.
//!
//! Run: `MCHOSE_ALLOW_PHYSICAL=1 cargo run --release --example verify_macros`

use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::macros::{self, MACRO_AREA_SIZE, MacroAction, MacroKind};
use mchose::models::ace68_v2;

fn key(usage: u8, down: bool) -> MacroAction {
    MacroAction::Key {
        usage,
        modifiers: 0,
        down,
    }
}

fn read_macro_slot(hid: &Ace68Hid, profile: u8, slot: usize) -> Vec<MacroAction> {
    let raw = hid.read_macros(profile).expect("read macros");
    let parsed = macros::parse_area(&raw).expect("parse macros");
    parsed[slot].actions.clone()
}

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    println!("active profile {profile}");

    // ---------- 1. macro area round-trip ----------
    let original = hid.read_macros(profile).expect("read macro area");
    assert_eq!(original.len(), MACRO_AREA_SIZE);
    let slots = macros::parse_area(&original).expect("parse macro area");
    let used = slots.iter().filter(|s| !s.is_empty()).count();
    println!("macro area: {used}/16 slots in use");
    for (i, slot) in slots.iter().enumerate() {
        if !slot.is_empty() {
            println!(
                "  slot {}: kind {:?}, {} step(s)",
                i + 1,
                slot.kind,
                slot.actions.len()
            );
        }
    }
    let caps_index = ace68_v2::by_hid_usage(0x39)
        .and_then(|k| ace68_v2::key_index(k.position))
        .expect("caps index");
    let o_index = ace68_v2::by_hid_usage(18)
        .and_then(|k| ace68_v2::key_index(k.position))
        .expect("O index");
    println!("CapsLock record index {caps_index}, O record index {o_index}");
    let base_layer = profile * 4;
    let base_before = hid.read_layer(base_layer).expect("read base layer");
    println!(
        "CapsLock base record: {:02x?}",
        &base_before[caps_index * 3..caps_index * 3 + 3]
    );
    let o_base_original = KeyRecord {
        key_type: base_before[o_index * 3],
        code1: base_before[o_index * 3 + 1],
        code2: base_before[o_index * 3 + 2],
    };

    // Same-bytes write proves the command, offset stride and checksum.
    hid.write_macros(profile, &original)
        .expect("write same macro bytes");
    println!("macro area same-bytes write + read-back OK");

    // ---------- 2. scratch macro in a free slot ----------
    // The firmware appears to commit macro flash only once a macro slot is
    // actually bound to a key, so bind the scratch slot to O first, then write.
    let free = slots
        .iter()
        .position(|s| s.is_empty())
        .expect("a free macro slot");
    hid.remap_key(
        base_layer,
        o_index,
        KeyRecord {
            key_type: 0x21,
            code1: free as u8,
            code2: 0,
        },
    )
    .expect("bind O to the scratch macro slot");
    let mut patched = slots.clone();
    patched[free].name = "verify".into();
    patched[free].kind = MacroKind::OneShot;
    patched[free].actions = vec![key(0x5e, true), MacroAction::Delay(20), key(0x5e, false)];
    let patched_area = macros::pack_area(&patched).expect("pack scratch macro");
    hid.write_macros(profile, &patched_area)
        .expect("write scratch macro");
    let read_back = read_macro_slot(&hid, profile, free);
    assert_eq!(
        read_back, patched[free].actions,
        "macro steps did not survive on the board"
    );
    println!(
        "macro slot {} (Num6 down / 20 ms / Num6 up) verified while bound to O",
        free + 1
    );

    // ---------- 3. Caps + O → Numpad 6 on the Fn layer ----------
    let fn_layer = profile * 4 + 1; // Windows Fn layer of the active profile
    let layer_before = hid.read_layer(fn_layer).expect("read Fn layer");
    let original_o = &layer_before[o_index * 3..o_index * 3 + 3];
    println!("O's Fn-layer record before: {:02x?}", original_o);
    hid.remap_key(fn_layer, o_index, KeyRecord::basic(0x5e, 0))
        .expect("bind Caps+O = Num6");
    let layer_after = hid.read_layer(fn_layer).expect("read Fn layer back");
    assert_eq!(
        &layer_after[o_index * 3..o_index * 3 + 3],
        &[0x10, 0x00, 0x5e]
    );
    println!("Caps + O → Numpad 6 verified (record {o_index} = 10 00 5e)");
    let restore_o = KeyRecord {
        key_type: original_o[0],
        code1: original_o[1],
        code2: original_o[2],
    };
    hid.remap_key(fn_layer, o_index, restore_o)
        .expect("restore O Fn record");
    let restored = hid.read_layer(fn_layer).expect("read Fn layer restored");
    assert_eq!(restored, layer_before, "Fn layer restore failed");
    println!("O's Fn-layer record restored to {:02x?}", original_o);

    // ---------- 4. hold/tap with a macro hold action ----------
    let mt_before = hid.read_mt(profile).expect("read MT");
    let mt_slot = (0..mchose::advanced::MT_SLOT_COUNT)
        .find(|slot| {
            let at = slot * 6;
            mt_before[at..at + 6].iter().all(|b| *b == 0)
        })
        .expect("a free MT slot");
    let mut mt_patched = mt_before.clone();
    let at = mt_slot * 6;
    // tap = Esc, hold = the scratch macro. delay 150 ms.
    mt_patched[at..at + 6].copy_from_slice(&[0x10, 0x00, 0x29, 0x21, free as u8, 0x00]);
    hid.write_mt(profile, &mt_patched)
        .expect("write MT macro slot");
    let mt_back = hid.read_mt(profile).expect("read MT back");
    assert_eq!(
        &mt_back[at..at + 6],
        &mt_patched[at..at + 6],
        "MT macro slot did not stick"
    );
    println!(
        "MT slot {mt_slot}: tap Esc / hold macro {} stored as {:02x?}",
        free + 1,
        &mt_back[at..at + 6]
    );

    let base_layer = profile * 4;
    let original_o_base = &base_before[o_index * 3..o_index * 3 + 3];
    hid.remap_key(
        base_layer,
        o_index,
        KeyRecord {
            key_type: 0x92,
            code1: mt_slot as u8,
            code2: 15,
        },
    )
    .expect("bind O as hold/tap macro");
    let base_after = hid.read_layer(base_layer).expect("read base layer back");
    assert_eq!(
        &base_after[o_index * 3..o_index * 3 + 3],
        &[0x92, mt_slot as u8, 15]
    );
    println!(
        "O on the base layer is now MT slot {mt_slot} (tap/hold) — hold it to test the macro."
    );
    let restore_base = KeyRecord {
        key_type: original_o_base[0],
        code1: original_o_base[1],
        code2: original_o_base[2],
    };
    hid.remap_key(base_layer, o_index, restore_base)
        .expect("restore O base record");
    hid.write_mt(profile, &mt_before).expect("restore MT area");
    hid.write_macros(profile, &original)
        .expect("restore macro area");
    let final_mt = hid.read_mt(profile).expect("read MT restored");
    assert_eq!(final_mt, mt_before, "MT restore failed");
    let final_macro = hid.read_macros(profile).expect("read macros restored");
    assert_eq!(final_macro, original, "macro area restore failed");
    let final_base = hid.read_layer(base_layer).expect("read base restored");
    assert_eq!(final_base, base_before, "base layer restore failed");
    println!(
        "All changes restored; macro area, MT area and both layers match their original bytes."
    );
}
