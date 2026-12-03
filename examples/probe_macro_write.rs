//! Probe the macro write path one 56-byte chunk at a time and report where the
//! subsequent read fails. Restores the original area afterwards.
use mchose::ace68::Ace68Hid;

fn main() {
    let hid = Ace68Hid::open_for_app().expect("open");
    let profile = hid.active_profile().unwrap_or(0);
    let original = hid.read_macros(profile).expect("read");
    println!(
        "profile {profile}, original nonzero = {}",
        original.iter().filter(|b| **b != 0).count()
    );

    let area = mchose::macros::pack_area(&mchose::macros::parse_area(&original).unwrap()).unwrap();
    let offset = profile as u16 * 2048;
    for (i, chunk) in area.chunks(56).enumerate() {
        let at = offset + (i * 56) as u16;
        hid.write_region(0x0d, at, chunk).expect("write chunk");
        std::thread::sleep(std::time::Duration::from_millis(10));
        match hid.read_region(0x0c, at, chunk.len() as u16) {
            Ok(back) => println!("chunk {i:02} @{at}: match={}", back == chunk),
            Err(e) => {
                println!("chunk {i:02} @{at}: READ FAILED {e}");
                break;
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    match hid.read_macros(profile) {
        Ok(back) => {
            println!(
                "full read after writes: {} bytes, matches packed = {}",
                back.len(),
                back == area
            );
            let diff: Vec<usize> = back
                .iter()
                .zip(area.iter())
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| i)
                .collect();
            println!(
                "differing bytes: {} (first {:?})",
                diff.len(),
                &diff[..diff.len().min(16)]
            );
        }
        Err(e) => println!("full read failed: {e}"),
    }
    hid.write_macros(profile, &original).expect("restore");
    println!(
        "restored: {}",
        hid.read_macros(profile).unwrap() == original
    );
}
