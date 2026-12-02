//! Verify the commands the new UI depends on, against the live board:
//! profile switch (0x0f), rapid-trigger read/write (0xa0/0xa1) via the typed
//! codec, and that a profile switch really changes the active area.

use mchose::ace68::Ace68Hid;
use mchose::travel::{RT_AREA_SIZE, TravelMap};

fn active_profile(hid: &Ace68Hid) -> Option<u8> {
    // Every layer's index 84 carries `f0 ff <profile>` on this firmware.
    let layer = hid.read_layer(0).ok()?;
    let at = 84 * 3;
    if layer[at] == 0xf0 && layer[at + 1] == 0xff {
        Some(layer[at + 2])
    } else {
        None
    }
}

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let start = active_profile(&hid);
    println!("active profile marker before: {start:?} (raw index84 on layer0)");

    for profile in 0u8..3 {
        match hid.switch_profile(profile) {
            Ok(()) => {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let now = active_profile(&hid);
                println!("switch_profile({profile}) → marker {now:?}");
            }
            Err(error) => println!("switch_profile({profile}) FAILED: {error}"),
        }
    }
    if let Some(original) = start {
        let _ = hid.switch_profile(original);
        std::thread::sleep(std::time::Duration::from_millis(400));
        println!("restored marker: {:?}", active_profile(&hid));
    }

    // Typed rapid-trigger view of profile 0.
    let raw = hid
        .read_region(0xa0, 0, RT_AREA_SIZE as u16)
        .expect("rt read");
    let mut travel = TravelMap::from_bytes(0, raw.clone()).expect("parse travel");
    println!("\nkey 0: {:?}", travel.get(0));
    println!("key 38: {:?}", travel.get(38));

    let before = travel.get(0).unwrap();
    let mut changed = before;
    changed.actuation = 120;
    if travel.set(0, changed) {
        let ranges = travel.changed_ranges(56);
        println!("changed ranges for a single actuation edit: {ranges:?}");
        let (offset, len) = ranges[0];
        hid.write_region(
            0xa1,
            offset,
            &travel.bytes()[offset as usize..offset as usize + len],
        )
        .expect("write");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let back = hid
            .read_region(0xa0, 0, RT_AREA_SIZE as u16)
            .expect("reread");
        let after = TravelMap::from_bytes(0, back).expect("reparse");
        println!("key 0 after write: {:?}", after.get(0));
        // Restore.
        hid.write_region(0xa1, offset, &raw[offset as usize..offset as usize + len])
            .expect("restore");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let restored = hid
            .read_region(0xa0, 0, RT_AREA_SIZE as u16)
            .expect("reread2");
        println!("restore exact: {}", restored == raw);
    } else {
        println!("set() reported no change (unexpected)");
    }
}
