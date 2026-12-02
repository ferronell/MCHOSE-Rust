//! Probe the extra ACE68 command surface (funcConfig, base, RT, SOCD/MT/TGL, macro).

use mchose::ace68::{Ace68Codec, Ace68Hid, CHUNK_SIZE, REPORT_SIZE};

fn main() {
    let hid = Ace68Hid::open().expect("open");
    for (label, cmd, off, len) in [
        ("info(0x03)", 0x03u8, 0u16, 56u16),
        ("base(0x04)", 0x04, 0, 56),
        ("funcConfig/layer4(0x05)", 0x05, 64 * 4, 64),
        ("keyTrigger/layer4(0xa0)", 0xa0, 0, 64),
        ("travel(0xa1 read?)", 0xa1, 4 * 1024, 64),
        ("dks(0xa2)", 0xa2, 4 * 768, 96),
        ("mt(0xa4)", 0xa4, 4 * 256, 96),
        ("tgl(0xa6)", 0xa6, 4 * 128, 64),
        ("macro(0x0c)", 0x0c, 0, 64),
        ("realtimeLight(0xde)", 0xde, 0, 48),
    ] {
        match read(&hid, cmd, off, len) {
            Ok(bytes) => println!("{label:26} {bytes:02x?}"),
            Err(error) => println!("{label:26} ERR {error}"),
        }
    }
    // What do the read helper requests look like?
    let _ = Ace68Codec::encode_read(0x05, 0, CHUNK_SIZE as u8);
    println!("report size {REPORT_SIZE}");
}

fn read(hid: &Ace68Hid, cmd: u8, offset: u16, len: u16) -> Result<Vec<u8>, String> {
    hid.read_region(cmd, offset, len).map_err(|e| e.to_string())
}
