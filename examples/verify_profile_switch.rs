//! Verify active_profile()/switch_profile() against the live board.

use mchose::ace68::Ace68Hid;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let start = hid.active_profile().expect("active profile");
    println!("active_profile() = {start}");

    for want in 0u8..3 {
        hid.switch_profile(want).expect("switch");
        let now = hid.active_profile().expect("active profile");
        println!("switch_profile({want}) → active_profile() = {now}");
    }
    hid.switch_profile(start).expect("restore");
    println!(
        "restored to {}",
        hid.active_profile().expect("active profile")
    );
}
