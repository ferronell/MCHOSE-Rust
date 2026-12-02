//! Verify the lighting-effect table against the board: set each effect in the
//! profile function config, read it back, then restore the original block.
//!
//! This proves which effect ids this firmware accepts and that writing only the
//! lighting bytes of the func-config block is safe.

use mchose::ace68::Ace68Hid;
use mchose::func_config::FuncConfig;

const NAMES: &[(u8, &str)] = &[
    (0, "Off"),
    (1, "Aurora"),
    (2, "Shadow Steps"),
    (3, "Tranquility"),
    (4, "Pulsation"),
    (5, "Flower Dance"),
    (6, "Tidal Rhythm"),
    (7, "Surging Tide"),
    (8, "Colourful Fountain"),
    (9, "Galaxy Roaming"),
    (10, "Spiral"),
    (11, "Surge Rhythm"),
    (12, "Ocean"),
    (13, "Ripple Dance"),
    (14, "Ripple"),
    (15, "Instant Flash"),
    (16, "Matrix Shadows"),
    (17, "Melody Piano"),
    (18, "Flow Dance"),
    (19, "Raining"),
    (20, "Stars"),
    (21, "Fireworks"),
    (22, "Ripple Flow"),
    (23, "Sword Array"),
    (255, "Off (explicit)"),
];

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    let base = 64 * profile as u16;

    let original = hid.read_region(0x05, base, 64).expect("read func config");
    let config = FuncConfig::parse(profile, &original).expect("parse");
    println!(
        "profile {profile}: effect={} brightness={} speed={} colour={:?}",
        config.main_effect, config.main_brightness, config.main_speed, config.main_colour
    );

    for (id, name) in NAMES {
        let mut block = original.clone();
        let mut next = config;
        next.main_effect = *id;
        next.apply(&mut block);
        if let Err(error) = hid.write_region(0x06, base, &block) {
            println!("{id:3} {name:26} write FAILED: {error}");
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(350));
        match hid.read_region(0x05, base, 64) {
            Ok(back) => {
                let parsed = FuncConfig::parse(profile, &back).expect("parse back");
                let ok = parsed.main_effect == *id;
                println!(
                    "{id:3} {name:26} {} (read back {})",
                    if ok { "accepted" } else { "CLAMPED" },
                    parsed.main_effect
                );
            }
            Err(error) => println!("{id:3} {name:26} readback FAILED: {error}"),
        }
    }

    // Restore exactly.
    hid.write_region(0x06, base, &original).expect("restore");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let restored = hid.read_region(0x05, base, 64).expect("reread");
    println!("restore exact: {}", restored == original);
    let back = FuncConfig::parse(profile, &restored).expect("parse restored");
    println!("restored effect: {}", back.main_effect);
}
