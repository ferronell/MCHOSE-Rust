//! Verify advanced-key areas round-trip on real hardware.
//!
//! Reads DKS/MT/TGL for profile 0, writes the same bytes back, and asserts the
//! read-back matches. Then patches MT slot 0 with a tap-CapsLock/hold-Fn example,
//! verifies, and restores the original slot.

use mchose::ace68::Ace68Hid;

fn roundtrip(
    name: &str,
    hid: &Ace68Hid,
    profile: u8,
    read: fn(&Ace68Hid, u8) -> Result<Vec<u8>, mchose::ace68::Ace68Error>,
    write: fn(&Ace68Hid, u8, &[u8]) -> Result<(), mchose::ace68::Ace68Error>,
) {
    let original = read(hid, profile).expect("read");
    write(hid, profile, &original).expect("write same");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let back = read(hid, profile).expect("read back");
    assert_eq!(original, back, "{name} same-bytes round-trip failed");
    println!("{name}: {} bytes round-trip OK", original.len());
}

fn main() {
    let hid = Ace68Hid::open().expect("open keyboard");
    let profile = hid.active_profile().unwrap_or(0);
    println!("active profile {profile}");

    roundtrip(
        "DKS",
        &hid,
        profile,
        Ace68Hid::read_dks,
        Ace68Hid::write_dks,
    );
    roundtrip("MT", &hid, profile, Ace68Hid::read_mt, Ace68Hid::write_mt);
    roundtrip(
        "TGL",
        &hid,
        profile,
        Ace68Hid::read_tgl,
        Ace68Hid::write_tgl,
    );

    // Patch MT slot 0, verify, restore.
    let original = hid.read_mt(profile).expect("read mt");
    let mut patched = original.clone();
    // click = CapsLock (0x10, 0, 0x39), down = Fn (0x32, 0x01, 0)
    patched[0..6].copy_from_slice(&[0x10, 0x00, 0x39, 0x32, 0x01, 0x00]);
    hid.write_mt(profile, &patched).expect("write mt patch");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let back = hid.read_mt(profile).expect("read mt back");
    assert_eq!(&back[0..6], &patched[0..6], "MT patch did not stick");
    println!("MT slot 0 patch verified: {:02x?}", &back[0..6]);

    hid.write_mt(profile, &original).expect("restore mt");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let restored = hid.read_mt(profile).expect("read mt restored");
    assert_eq!(original, restored, "MT restore failed");
    println!("MT slot 0 restored.");
}
