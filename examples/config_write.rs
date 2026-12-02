//! Verify writes to the non-keymap config regions (funcConfig 0x06,
//! rapid-trigger 0xa1, lighting via funcConfig bytes) with byte-exact
//! save → no-op write → readback → restore.

use mchose::ace68::Ace68Hid;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");

    // ---- funcConfig (64 bytes per profile) ----
    for profile in [0u8, 1] {
        let original = hid
            .read_region(0x05, 64 * profile as u16, 64)
            .expect("read");
        println!("profile {profile} funcConfig: {}", hex(&original));

        // no-op write: identical bytes must read back identical
        hid.write_region(0x06, 64 * profile as u16, &original)
            .expect("no-op write");
        std::thread::sleep(std::time::Duration::from_millis(250));
        let back = hid
            .read_region(0x05, 64 * profile as u16, 64)
            .expect("reread");
        println!(
            "  no-op write round-trip: {}",
            if back == original { "OK" } else { "MISMATCH" }
        );
        if back != original {
            println!("  original: {}", hex(&original));
            println!("  back:     {}", hex(&back));
        }
    }

    // ---- rapid trigger (1024 bytes = 128 keys x 8, per profile) ----
    let original = hid.read_region(0xa0, 0, 1024).expect("read rt");
    println!("\nrt profile 0 first 8: {}", hex(&original[..8]));
    // Same bytes, but rewrite the actuation of key 0 from 150 to 151 and back.
    let mut tweaked = original.clone();
    tweaked[2] = 151;
    hid.write_region(0xa1, 0, &tweaked).expect("rt write");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let back = hid.read_region(0xa0, 0, 1024).expect("reread rt");
    println!(
        "  actuation write → key0 {:02x?} (expected 97 00 ..)",
        &back[..8]
    );
    hid.write_region(0xa1, 0, &original).expect("rt restore");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let restored = hid.read_region(0xa0, 0, 1024).expect("reread rt 2");
    println!(
        "  restore: {}",
        if restored == original {
            "OK"
        } else {
            "MISMATCH"
        }
    );
    if restored != original {
        println!("  original: {}", hex(&original[..16]));
        println!("  restored: {}", hex(&restored[..16]));
    }
}

fn hex(d: &[u8]) -> String {
    d.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
