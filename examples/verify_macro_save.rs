//! Verify the exact save order used by the UI on real hardware:
//!
//! 1. save a free macro slot *without* binding it, and require a non-empty
//!    read-back (the old code falsely claimed this failed because of queued ACKs),
//! 2. bind it to a scratch key and save a second macro body,
//! 3. restore the key and the whole macro area, verifying every byte.
//!
//! Run: `MCHOSE_ALLOW_PHYSICAL=1 cargo run --release --example verify_macro_save`

use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::macros::{self, MACRO_AREA_SIZE, MacroAction, MacroKind};
use mchose::models::ace68_v2;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    let layer_index = profile * 4; // Windows base of the active profile
    let o_index = ace68_v2::by_hid_usage(18)
        .and_then(|k| ace68_v2::key_index(k.position))
        .expect("O record index");

    let original = hid.read_macros(profile).expect("read macro area");
    assert_eq!(original.len(), MACRO_AREA_SIZE);
    let slots = macros::parse_area(&original).expect("parse macro area");
    let free = slots
        .iter()
        .position(|s| s.is_empty())
        .expect("a free macro slot");
    let base_before = hid.read_layer(layer_index).expect("read base layer");
    let original_o = KeyRecord {
        key_type: base_before[o_index * 3],
        code1: base_before[o_index * 3 + 1],
        code2: base_before[o_index * 3 + 2],
    };

    println!(
        "profile {profile}, scratch macro slot {}, O record {o_index}",
        free + 1
    );

    // Save macro without binding: this is the case that used to return blank.
    let expected = vec![
        MacroAction::Key {
            usage: 0x1e,
            modifiers: 0,
            down: true,
        },
        MacroAction::Delay(20),
        MacroAction::Key {
            usage: 0x1e,
            modifiers: 0,
            down: false,
        },
    ];
    let mut patched = slots.clone();
    patched[free].name = "save-order-check".into();
    patched[free].kind = MacroKind::OneShot;
    patched[free].actions = expected.clone();
    let area = macros::pack_area(&patched).expect("pack macro area");
    hid.write_macros(profile, &area)
        .expect("write unbound macro");
    let read_back = hid.read_macros(profile).expect("read unbound macro back");
    assert_eq!(read_back, area);
    assert_eq!(
        macros::parse_area(&read_back).unwrap()[free].actions,
        expected
    );
    println!("slot {} saved and read back while unbound", free + 1);

    // Save + bind follows the same order as apply_all: key binding, then body.
    hid.remap_key(
        layer_index,
        o_index,
        KeyRecord {
            key_type: 0x21,
            code1: free as u8,
            code2: 0,
        },
    )
    .expect("bind scratch slot to O");
    patched[free].actions = vec![
        MacroAction::Key {
            usage: 0x5e,
            modifiers: 0,
            down: true,
        },
        MacroAction::Key {
            usage: 0x5e,
            modifiers: 0,
            down: false,
        },
    ];
    let area = macros::pack_area(&patched).expect("pack bound macro");
    hid.write_macros(profile, &area)
        .expect("write macro body after binding");

    let read_back = hid.read_macros(profile).expect("read macro area back");
    assert_eq!(read_back, area, "macro area read-back mismatch");
    let parsed = macros::parse_area(&read_back).expect("parse read-back");
    assert_eq!(
        parsed[free].actions, patched[free].actions,
        "slot came back blank or different"
    );
    assert_eq!(parsed[free].kind, MacroKind::OneShot);
    println!(
        "slot {} also survived Save + bind: 2 steps, kind once",
        free + 1
    );

    // Restore both areas and prove byte equality.
    hid.remap_key(layer_index, o_index, original_o)
        .expect("restore O");
    hid.write_macros(profile, &original)
        .expect("restore macro area");
    assert_eq!(
        hid.read_layer(layer_index).expect("read restored layer"),
        base_before
    );
    assert_eq!(
        hid.read_macros(profile).expect("read restored macros"),
        original
    );
    println!("O binding and macro area restored byte-for-byte; no user config changed.");
}
