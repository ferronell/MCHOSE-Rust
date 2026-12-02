//! Repair keys zeroed by the failed full-layer probe restore.
//! Restores physical defaults from the ACE68 model, preserving the intentional
//! Caps MT and RAlt custom records and never touching the Fn layers.
use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::models::ace68_v2;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    let mut repaired = 0;
    for layer in [profile * 4, profile * 4 + 2] {
        let data = hid.read_layer(layer).expect("read layer");
        for key in ace68_v2::KEYS {
            let Some(index) = ace68_v2::key_index(key.position) else {
                continue;
            };
            let at = index * 3;
            let record = &data[at..at + 3];
            if record.iter().any(|b| *b != 0) && record[0] != 0 {
                continue;
            }
            let usage = key.hid_usage;
            let restored = if (0xe0..=0xe7).contains(&usage) {
                KeyRecord::basic(0, 1 << (usage - 0xe0))
            } else if usage <= 0xff {
                KeyRecord::basic(usage as u8, 0)
            } else {
                continue;
            };
            println!(
                "layer {layer} index {index} ({}) -> {:02x?}",
                key.name,
                restored.to_bytes()
            );
            hid.remap_key(layer, index, restored)
                .expect("restore default key");
            repaired += 1;
        }
    }
    println!("repaired {repaired} zeroed base-layer key records");
}
