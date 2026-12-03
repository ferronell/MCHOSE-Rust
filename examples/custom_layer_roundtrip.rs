//! End-to-end hardware check of the custom-layer (12–15) code path the GUI
//! uses: bind a trigger, write it, verify on the board, unbind, verify again.
//!
//! This exercises `mchose::custom_layers` exactly as `mchose-ui` does — the
//! same staged bind/unbind/seed functions — so a pass here is evidence the GUI
//! wiring is correct and not just that the library compiles.
//!
//!   custom_layer_roundtrip <trigger-usage-hex> <layer 12-15>

use mchose::ace68::{Ace68Hid, KeyRecord, LAYER_SIZE};
use mchose::advanced::MT_SLOT_SIZE;
use mchose::custom_layers;
use mchose::models::ace68_v2;

fn usage_from_arg(text: &str) -> u8 {
    u8::from_str_radix(text.trim_start_matches("0x"), 16).expect("hex usage")
}

fn index_of(usage: u8) -> usize {
    ace68_v2::by_hid_usage(usage as u16)
        .and_then(|k| ace68_v2::key_index(k.position))
        .unwrap_or_else(|| panic!("no key with HID usage {usage:#04x} on this model"))
}

fn record(layer: &[u8], index: usize) -> [u8; 3] {
    [layer[index * 3], layer[index * 3 + 1], layer[index * 3 + 2]]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let trigger = usage_from_arg(args.first().map(String::as_str).unwrap_or("e6"));
    let layer: u8 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(14);
    let index = index_of(trigger);

    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().expect("active profile");
    let base_idx = profile * 4;

    let base_before = hid.read_layer(base_idx).expect("read base");
    let mt_before = hid.read_mt(profile).expect("read MT");

    println!("profile {profile}; base area {base_idx}; trigger idx {index}");
    println!("  base before {:02x?}", record(&base_before, index));

    // ---- bind, exactly as the GUI stages it -------------------------------
    let mut base = base_before.clone();
    let mut mt = mt_before.clone();
    let bound = custom_layers::bind(&mut base, &mut mt, index, layer, 150).expect("stage bind");
    println!(
        "  staged: MT slot {} tap {:02x?} hold f0 ff {layer:02x}",
        bound.slot, bound.tap
    );

    // ---- write in the GUI's Apply order: MT first, then the keymap --------
    // The keymap window write only carries one record, so write exactly the
    // record the bind produced.
    hid.write_mt(profile, &mt).expect("write MT");
    std::thread::sleep(std::time::Duration::from_millis(250));
    let want = record(&base, index);
    hid.remap_key(
        base_idx,
        index,
        KeyRecord {
            key_type: want[0],
            code1: want[1],
            code2: want[2],
        },
    )
    .expect("write trigger record");

    // ---- verify on the board ---------------------------------------------
    let base_back = hid.read_layer(base_idx).expect("read base back");
    let mt_back = hid.read_mt(profile).expect("read MT back");
    let got_base = record(&base_back, index);
    let got_mt = &mt_back[bound.slot as usize * MT_SLOT_SIZE..][..MT_SLOT_SIZE];
    println!("  after write: base {:02x?}  MT {got_mt:02x?}", got_base);
    assert_eq!(got_base, want, "trigger record did not stick");
    assert_eq!(
        got_mt,
        &mt[bound.slot as usize * MT_SLOT_SIZE..][..MT_SLOT_SIZE],
        "MT slot did not stick"
    );
    println!("  BIND VERIFIED on the board");

    // ---- unbind, again through the shared library ------------------------
    let mut base = base_back;
    let mut mt = mt_back.clone();
    let restored = custom_layers::unbind(&mut base, &mut mt, index).expect("stage unbind");
    hid.remap_key(
        base_idx,
        index,
        KeyRecord {
            key_type: restored[0],
            code1: restored[1],
            code2: restored[2],
        },
    )
    .expect("write restore");
    if mt != mt_back {
        hid.write_mt(profile, &mt).expect("clear MT");
    }
    std::thread::sleep(std::time::Duration::from_millis(250));

    let base_final = hid.read_layer(base_idx).expect("read base final");
    println!("  restored {:02x?} -> board {:02x?}", restored, record(&base_final, index));
    assert_eq!(record(&base_final, index), record(&base_before, index));
    println!("  UNBIND VERIFIED — base layer back to its original record");

    // Every other record must be untouched by the round trip.
    let changed = (0..LAYER_SIZE / 3)
        .filter(|i| record(&base_final, *i) != record(&base_before, *i))
        .count();
    println!("  {changed} other record(s) differ from the pre-test base layer");
    assert_eq!(changed, 0, "the round trip disturbed other keys");
    println!("\ncustom-layer bind/unbind path verified end to end.");
}
