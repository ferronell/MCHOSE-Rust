//! Hardware check of the "seed a custom layer from the base layer" path.
//!
//! Seeds layer 12 from the active profile's Windows base layer, writes it the
//! way the GUI's Apply does (a full 384-byte `write_layer`), reads it back and
//! compares record by record, then restores the layer's original contents so
//! the board is left exactly as found.
//!
//!   custom_layer_seed_check <layer 12-15> [--keep]

use mchose::ace68::{Ace68Hid, LAYER_SIZE};
use mchose::custom_layers::{self, FN_RECORD_INDEX, STOCK_FN_LAYER};

fn record(layer: &[u8], index: usize) -> [u8; 3] {
    [layer[index * 3], layer[index * 3 + 1], layer[index * 3 + 2]]
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let layer: u8 = args.first().and_then(|s| s.parse().ok()).unwrap_or(12);
    let keep = args.iter().any(|arg| arg == "--keep");
    assert!((12..=15).contains(&layer), "use one of 12..=15");

    let hid = Ace68Hid::open_for_app().expect("open keyboard");
    let profile = hid.active_profile().expect("active profile");
    let base = hid.read_layer(profile * 4).expect("read base");
    let original = hid.read_layer(layer).expect("read custom layer");

    println!("profile {profile}; seeding layer {layer} from base area {}", profile * 4);
    println!(
        "  before: {} non-empty records, Fn key {:02x?}",
        custom_layers::populated_count(&original),
        record(&original, FN_RECORD_INDEX)
    );

    let mut seeded = original.clone();
    assert!(custom_layers::seed(&mut seeded, &base), "seed failed");
    println!(
        "  staged: Fn key {:02x?}, expected f0 ff {STOCK_FN_LAYER:02x}",
        record(&seeded, FN_RECORD_INDEX)
    );
    assert_eq!(
        custom_layers::differing_indices(&seeded, &base),
        Vec::<usize>::new(),
        "a fresh seed must not differ from base (Fn pointer is excluded)"
    );
    // ---- write it the way Apply does -------------------------------------
    hid.write_layer(layer, &seeded).expect("write layer");
    std::thread::sleep(std::time::Duration::from_millis(400));

    let back = hid.read_layer(layer).expect("read layer back");
    let mismatched: Vec<usize> = (0..LAYER_SIZE / 3)
        .filter(|i| record(&back, *i) != record(&seeded, *i))
        .collect();
    println!(
        "  after write: Fn key {:02x?}, {} record(s) differ from what was written {:?}",
        record(&back, FN_RECORD_INDEX),
        mismatched.len(),
        &mismatched[..mismatched.len().min(8)]
    );
    assert!(mismatched.is_empty(), "seeded layer did not land byte for byte");
    println!("  SEED VERIFIED — full 384-byte layer written and read back identical");

    if keep {
        println!("\n--keep given; layer {layer} left seeded.");
        return;
    }
    hid.write_layer(layer, &original).expect("restore layer");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let restored = hid.read_layer(layer).expect("read restored layer");
    let drift: Vec<usize> = (0..LAYER_SIZE / 3)
        .filter(|i| record(&restored, *i) != record(&original, *i))
        .collect();
    println!(
        "  restore: {} record(s) differ from the original {:?}",
        drift.len(),
        &drift[..drift.len().min(8)]
    );
    assert!(drift.is_empty(), "restore did not put the layer back");
    println!("\nseed path verified; board left as found.");
}
