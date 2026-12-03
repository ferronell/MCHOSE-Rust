//! Dump all 16 keymap layers to a JSON snapshot file.
use mchose::ace68::Ace68Hid;
use std::fmt::Write as _;

fn main() {
    let hid = Ace68Hid::open().expect("open");
    let out = std::env::args().nth(1).unwrap_or_else(|| "layers-snapshot.json".into());
    let mut s = String::from("{\n");
    for layer in 0u8..16 {
        let data = hid.read_layer(layer).expect("read layer");
        let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
        let sep = if layer == 15 { "" } else { "," };
        writeln!(s, "  \"{layer}\": \"{hex}\"{sep}").unwrap();
    }
    s.push_str("}\n");
    std::fs::write(&out, s).unwrap();
    println!("wrote {out}");
}
