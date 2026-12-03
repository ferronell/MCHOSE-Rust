//! Read-only dump of the macro area for the active profile.
use mchose::ace68::Ace68Hid;

fn main() {
    let hid = Ace68Hid::open().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    println!("active profile {profile}");
    for profile in 0..3u8 {
        match hid.read_macros(profile) {
            Ok(raw) => {
                println!(
                    "profile {profile}: {} bytes, nonzero={}",
                    raw.len(),
                    raw.iter().filter(|b| **b != 0).count()
                );
                for (i, chunk) in raw.chunks(56).enumerate() {
                    if chunk.iter().any(|b| *b != 0) {
                        println!("  {:04x}: {:02x?}", i * 56, chunk);
                    }
                }
            }
            Err(e) => println!("profile {profile}: {e}"),
        }
    }
}
