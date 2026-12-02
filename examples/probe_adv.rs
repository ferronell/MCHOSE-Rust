use mchose::ace68::Ace68Hid;
fn main() {
    let hid = Ace68Hid::open().expect("open");
    for (label, cmd, off, len) in [
        ("dks p0 0xa2", 0xa2u8, 0u16, 48u16),
        ("mt p0 0xa4", 0xa4, 0, 48),
        ("tgl p0 0xa6", 0xa6, 0, 48),
    ] {
        match hid.read_region(cmd, off, len) {
            Ok(b) => println!("{label:16} {b:02x?}"),
            Err(e) => println!("{label:16} ERR {e}"),
        }
    }
}
