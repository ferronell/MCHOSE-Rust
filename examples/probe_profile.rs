//! Find the profile-switch path on this firmware.
//!
//! Vendor `getBase` (0x04) returns `[activeIdx, length, order0..]`, and the qhw
//! family switches profiles by writing that block back with byte 0 changed
//! (`setBase`, command 0x0e). Check it on the ACE68's 0x55 protocol.

use mchose::ace68::Ace68Hid;

fn base(hid: &Ace68Hid) -> Vec<u8> {
    hid.read_region(0x04, 0, 56).expect("read base")
}

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let original = base(&hid);
    println!("base: {}", hex(&original));
    let active_pos = original[0];
    let length = original[1];
    let order: Vec<u8> = original[2..2 + length as usize].to_vec();
    println!("activePos={active_pos} length={length} order={order:?}");
    let active_profile = order.get(active_pos as usize).copied().unwrap_or(0);
    println!("=> active profile {active_profile}");

    for want in 0u8..length {
        let mut block = original.clone();
        block[0] = want;
        if let Err(error) = hid.write_region(0x0e, 0, &block) {
            println!("write setBase(pos={want}) failed: {error}");
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        let back = base(&hid);
        println!(
            "setBase(pos={want}) → base {} activePos={} profile={}",
            hex(&back[..8]),
            back[0],
            back[2 + back[0] as usize]
        );
    }

    // Restore.
    hid.write_region(0x0e, 0, &original).expect("restore");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let restored = base(&hid);
    println!(
        "restored: {} (exact={})",
        hex(&restored[..8]),
        restored == original
    );
}

fn hex(d: &[u8]) -> String {
    d.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
