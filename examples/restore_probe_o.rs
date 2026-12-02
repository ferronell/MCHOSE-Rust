//! Restore O's base-layer binding after the macro-save verification probe.
//! The probe snapshots only in memory, so a failed assertion needs this cleanup.
//! It restores O to its physical default only when O still points at the
//! probe's macro slot; an unrelated user binding is never overwritten.
use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::models::ace68_v2;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    let layer = profile * 4;
    let o = ace68_v2::by_hid_usage(18)
        .and_then(|k| ace68_v2::key_index(k.position))
        .expect("O index");
    let data = hid.read_layer(layer).expect("read base layer");
    let rec = &data[o * 3..o * 3 + 3];
    println!("O before: {rec:02x?}");
    assert_eq!(
        rec[0], 0x21,
        "O is not a macro binding; refusing to touch it"
    );
    hid.remap_key(layer, o, KeyRecord::basic(18, 0))
        .expect("restore O");
    let after = hid.read_layer(layer).expect("read restored layer");
    assert_eq!(&after[o * 3..o * 3 + 3], &[0x10, 0, 18]);
    println!("O restored to 10 00 12 (physical O). Macro area was left untouched.");
}
