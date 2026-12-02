//! Restore CapsLock to its stock tap-Caps/hold-Fn behavior after probe use.
//! Leaves all macros and all other MT slots untouched.
use mchose::ace68::{Ace68Hid, KeyRecord};
use mchose::models::ace68_v2;
fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    let caps = ace68_v2::by_hid_usage(0x39)
        .and_then(|k| ace68_v2::key_index(k.position))
        .unwrap();
    let mut mt = hid.read_mt(profile).unwrap();
    mt[0..6].copy_from_slice(&[0x10, 0x00, 0x39, 0x32, 0x01, 0x00]);
    mt[6 * 6..6 * 6 + 6].fill(0);
    hid.write_mt(profile, &mt)
        .expect("restore stock MT0 and clear probe slot 6");
    std::thread::sleep(std::time::Duration::from_millis(500));
    hid.remap_key(
        profile * 4,
        caps,
        KeyRecord {
            key_type: 0x92,
            code1: 0,
            code2: 15,
        },
    )
    .expect("restore Caps binding");
    assert_eq!(
        &hid.read_layer(profile * 4).unwrap()[caps * 3..caps * 3 + 3],
        &[0x92, 0, 15]
    );
    println!("Caps restored: tap CapsLock / hold Windows Fn, 150 ms. Macros untouched.");
}
