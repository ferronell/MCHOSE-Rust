//! Print what the UI would label each key, using the layer bytes actually on the
//! board, so label bugs are visible without a screenshot.

use mchose::ace68::Ace68Hid;
use mchose::layers::{Layer, LayerId};
use mchose::ui_layout::ROWS;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().expect("active");
    println!("active profile (0-based): {profile}");

    let base_id = LayerId::new(profile, 0, 0);
    let fn_id = LayerId::new(profile, 0, 1);
    let base = Layer::from_bytes(base_id, hid.read_layer(base_id.index()).expect("base")).unwrap();
    let fnl = Layer::from_bytes(fn_id, hid.read_layer(fn_id.index()).expect("fn")).unwrap();

    for row in ROWS {
        for key in *row {
            let Some(index) = mchose::models::ace68_v2::key_index(key.position) else {
                continue;
            };
            let base_rec = base.record(index).unwrap();
            let fn_rec = fnl.record(index).unwrap();
            let same = base_rec == fn_rec;
            println!(
                "{:>8} pos {:3} idx {:3} base {:02x?} fn {:02x?}{}",
                key.label,
                key.position,
                index,
                base_rec,
                fn_rec,
                if same { "   (same)" } else { "" }
            );
            if base_rec == [0, 0, 0] {
                println!("         ^ base record is all zeros");
            }
        }
    }
    let _ = hid;
}
