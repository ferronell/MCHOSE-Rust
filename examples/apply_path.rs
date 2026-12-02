//! End-to-end check of the UI's apply path: edit a Fn-layer record through the
//! same `layers`/`travel` types the app uses, write it, verify on the board,
//! then restore.

use mchose::ace68::Ace68Hid;
use mchose::layers::{Layer, LayerId};
use mchose::travel::TravelMap;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().expect("active");

    // ---- keymap: remap one record on the Fn layer of the active profile ----
    let fn_id = LayerId::new(profile, 0, 1);
    let base_bytes = hid.read_layer(fn_id.index()).expect("read fn layer");
    let mut layer = Layer::from_bytes(fn_id, base_bytes.clone()).expect("parse");

    // The `5` key (position 52) sits at record index 38.
    const INDEX: usize = 38;
    let original = layer.record(INDEX).expect("record");
    println!(
        "layer {} record {INDEX} original: {original:02x?}",
        fn_id.index()
    );

    // Play/Pause = consumer 0x00cd -> [0x30, 0xcd, 0x00].
    layer.set_record(INDEX, [0x30, 0xcd, 0x00]);
    assert_eq!(
        layer.changed_indices(),
        vec![INDEX],
        "only one record should change"
    );

    let changed = layer.record(INDEX).unwrap();
    hid.remap_key(
        fn_id.index(),
        INDEX,
        mchose::ace68::KeyRecord {
            key_type: changed[0],
            code1: changed[1],
            code2: changed[2],
        },
    )
    .expect("write");

    let after = hid.read_layer(fn_id.index()).expect("reread");
    let stored = &after[INDEX * 3..INDEX * 3 + 3];
    println!("written: {changed:02x?}  board holds: {stored:02x?}");
    assert_eq!(stored, changed, "board did not store the Fn-layer remap");

    // ---- restore ----
    hid.remap_key(
        fn_id.index(),
        INDEX,
        mchose::ace68::KeyRecord {
            key_type: original[0],
            code1: original[1],
            code2: original[2],
        },
    )
    .expect("restore");
    let restored = hid.read_layer(fn_id.index()).expect("reread2");
    let back = &restored[INDEX * 3..INDEX * 3 + 3];
    println!("restored to {back:02x?}");
    assert_eq!(back, original);
    assert_eq!(restored, base_bytes, "whole layer should be byte-identical");

    // ---- travel: actuation on one key, through the typed map ----
    let raw = hid
        .read_region(0xa0, 0, mchose::travel::RT_AREA_SIZE as u16)
        .expect("rt");
    let mut travel = TravelMap::from_bytes(profile, raw.clone()).expect("travel parse");
    let mut config = travel.get(INDEX).expect("switch");
    let before = config.actuation;
    config.actuation = if before == 120 { 150 } else { 120 };
    assert!(travel.set(INDEX, config));

    for (offset, len) in travel.changed_ranges(56) {
        let start = offset as usize;
        hid.write_region(0xa1, offset, &travel.bytes()[start..start + len])
            .expect("rt write");
    }
    std::thread::sleep(std::time::Duration::from_millis(350));
    let back = hid
        .read_region(0xa0, 0, mchose::travel::RT_AREA_SIZE as u16)
        .expect("rt2");
    let parsed = TravelMap::from_bytes(profile, back.clone()).expect("parse2");
    let got = parsed.get(INDEX).expect("switch2").actuation;
    println!("actuation {before} -> {} (board {got})", config.actuation);
    assert_eq!(got, config.actuation);

    // restore
    hid.write_region(0xa1, 0, &raw).expect("rt restore");
    std::thread::sleep(std::time::Duration::from_millis(350));
    let final_raw = hid
        .read_region(0xa0, 0, mchose::travel::RT_AREA_SIZE as u16)
        .expect("rt3");
    println!("travel restored exactly: {}", final_raw == raw);
    assert_eq!(final_raw, raw);

    println!("ALL APPLY-PATH CHECKS PASSED");
}
