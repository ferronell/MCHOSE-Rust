//! Dump the ACE68 layer map: every layer's 512-byte keymap area, and the
//! per-profile function config, so the Fn layer can be identified.

use mchose::ace68::Ace68Hid;

fn main() {
    let hid = Ace68Hid::open().expect("open");
    for layer in 0u8..12 {
        match hid.read_layer(layer) {
            Ok(data) => {
                let mut nz = Vec::new();
                for (i, rec) in data.chunks_exact(3).enumerate() {
                    if rec != [0, 0, 0] {
                        nz.push(format!("{i}:{:02x}{:02x}{:02x}", rec[0], rec[1], rec[2]));
                    }
                }
                println!("layer {layer:2} (0x{:04x})", 512 * layer as u16);
                println!("   {}", nz.join(" "));
            }
            Err(e) => println!("layer {layer:2} ERR {e}"),
        }
    }
    for profile in 0u8..5 {
        match hid.read_region(0x05, 64 * profile as u16, 64) {
            Ok(d) => println!("funcConfig profile {profile}: {}", hex(&d)),
            Err(e) => println!("funcConfig profile {profile} ERR {e}"),
        }
    }
    for off in 0u16..4 {
        match hid.read_region(0x0a, off, 24) {
            Ok(d) => println!("lightColours page {off}: {}", hex(&d)),
            Err(e) => println!("lightColours page {off} ERR {e}"),
        }
    }
}

fn hex(d: &[u8]) -> String {
    d.iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
