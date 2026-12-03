//! Test: give Caps its own Fn layer so 1 / Fn+1 / Caps+1 can all differ.
//!
//! Mechanism (from the stock firmware at FUN_08005718): an Fn record is
//! `f0 ff LL`, where LL is the keymap layer index used verbatim. The board
//! exposes 16 layers (0x0000..0x1E00); profiles occupy 0..11, so 12..15
//! are free. We bind Caps as MT(tap=CapsLock, hold=FN13=layer 13) and write
//! the Caps+key outputs into layer 13.
//!
//! Usage: caps_third_layer write|restore

use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::models::ace68_v2;

const CAPS_LAYER: u8 = 13;

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "write".into());
    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    let base_idx = profile * 4;

    let caps_idx = ace68_v2::by_hid_usage(0x39)
        .and_then(|k| ace68_v2::key_index(k.position))
        .expect("find Caps");
    let one_idx = ace68_v2::by_hid_usage(0x1e)
        .and_then(|k| ace68_v2::key_index(k.position))
        .expect("find 1");

    let base = hid.read_layer(base_idx).expect("read base");
    let caps_rec: Vec<u8> = base[caps_idx * 3..caps_idx * 3 + 3].to_vec();
    println!("profile {profile} base layer {base_idx}");
    println!("  Caps idx {caps_idx} record {:02x?}", caps_rec);
    println!("  '1'  idx {one_idx} record {:02x?}", &base[one_idx * 3..one_idx * 3 + 3]);

    let mt = hid.read_mt(profile).expect("read MT");
    let slot = caps_rec[1] as usize;
    println!("  MT area is {} slots; Caps record type {:02x} slot {}", mt.len() / 6, caps_rec[0], slot);

    if mode == "restore" {
        // Put Caps back to plain CapsLock and clear the Fn13 layer's '1'.
        hid.remap_key(base_idx, caps_idx, KeyRecord::basic(0x39, 0)).ok();
        let mut l = hid.read_layer(CAPS_LAYER).expect("read caps layer");
        l[one_idx * 3..one_idx * 3 + 3].copy_from_slice(&[0x10, 0x00, 0x1e]);
        hid.write_layer(CAPS_LAYER, &l).expect("write layer");
        println!("restored");
        return;
    }

    // 1. Caps -> MT slot 0, tap CapsLock, hold FN13 (layer 13), 150ms
    let mut new_mt = mt.clone();
    new_mt[0..6].copy_from_slice(&[
        0x10, 0x00, 0x39, // tap: CapsLock
        0xf0, 0xff, CAPS_LAYER, // hold: Fn with layer index 13
    ]);
    hid.write_mt(profile, &new_mt).expect("write MT");
    hid.remap_key(base_idx, caps_idx, KeyRecord { key_type: 0x92, code1: 0, code2: 15 })
        .expect("bind Caps to MT slot 0");

    // 2. Layer 13 '1' -> Numpad 6 (distinct, obviously different output).
    //    Use remap_key: it sends with ACK draining and verifies the read-back.
    let l = hid.read_layer(CAPS_LAYER).expect("read caps layer");
    println!("  layer {CAPS_LAYER} '1' before {:02x?}", &l[one_idx * 3..one_idx * 3 + 3]);
    hid.remap_key(CAPS_LAYER, one_idx, KeyRecord::basic(0x5e, 0))
        .expect("write caps layer");

    // 3. Read back
    std::thread::sleep(std::time::Duration::from_millis(600));
    let base2 = hid.read_layer(base_idx).expect("verify base");
    let mt2 = hid.read_mt(profile).expect("verify MT");
    let l2 = hid.read_layer(CAPS_LAYER).expect("verify layer");
    println!("\n=== state written ===");
    println!("  Caps record      {:02x?}", &base2[caps_idx * 3..caps_idx * 3 + 3]);
    println!("  MT slot 0        {:02x?}", &mt2[0..6]);
    println!("  layer {CAPS_LAYER} '1'     {:02x?}", &l2[one_idx * 3..one_idx * 3 + 3]);
    println!("\ntest: 1 -> '1' | Fn+1 -> F1 | Caps+1 -> Numpad 6 | tap Caps -> CapsLock");
}
