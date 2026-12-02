//! Inspect current Caps MT slot after a probe interruption. Read-only.
use mchose::ace68::Ace68Hid;
use mchose::models::ace68_v2;
fn main() {
    let hid = Ace68Hid::open().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    let base = hid.read_layer(profile * 4).unwrap();
    let caps = ace68_v2::by_hid_usage(0x39)
        .and_then(|k| ace68_v2::key_index(k.position))
        .unwrap();
    let rec = &base[caps * 3..caps * 3 + 3];
    let mt = hid.read_mt(profile).unwrap();
    println!("Caps record: {rec:02x?}");
    if rec[0] == 0x92 {
        let slot = rec[1] as usize;
        println!(
            "active MT slot {slot}: {:02x?}",
            &mt[slot * 6..slot * 6 + 6]
        );
    }
    for (i, chunk) in mt.chunks_exact(6).enumerate() {
        if chunk.iter().any(|b| *b != 0) {
            println!("MT {i}: {chunk:02x?}");
        }
    }
}
