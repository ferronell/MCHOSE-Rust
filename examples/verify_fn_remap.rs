//! Verify remapping a key to Fn and restoring it.

use mchose::ace68::{Ace68Hid, KeyRecord};

fn main() {
    let hid = Ace68Hid::open().expect("open keyboard");
    let layer = 4; // Windows base, profile 1
    let index = 46; // CapsLock position
    let original = hid.read_layer(layer).expect("read layer");
    let original_rec = [
        original[index * 3],
        original[index * 3 + 1],
        original[index * 3 + 2],
    ];
    println!("original record {index}: {:02x?}", original_rec);

    let fn_record = KeyRecord {
        key_type: 0x32,
        code1: 0x01,
        code2: 0x00,
    };
    hid.remap_key(layer, index, fn_record).expect("remap to Fn");
    let back = hid.read_layer(layer).expect("read back");
    assert_eq!(
        &back[index * 3..index * 3 + 3],
        &[0x32, 0x01, 0x00],
        "Fn remap did not stick"
    );
    println!(
        "Fn remap verified: {:02x?}",
        &back[index * 3..index * 3 + 3]
    );

    let restore = KeyRecord {
        key_type: original_rec[0],
        code1: original_rec[1],
        code2: original_rec[2],
    };
    hid.remap_key(layer, index, restore).expect("restore");
    let restored = hid.read_layer(layer).expect("read restored");
    assert_eq!(
        &restored[index * 3..index * 3 + 3],
        &original_rec,
        "restore failed"
    );
    println!("restored: {:02x?}", original_rec);
}
