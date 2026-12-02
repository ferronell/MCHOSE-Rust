//! Probe using the real codec framing (correct checksum) to confirm the board answers.
use std::ffi::CString;

use mchose::ace68::{Ace68Codec, REPORT_SIZE};

fn main() {
    let api = hidapi::HidApi::new().unwrap();
    let target = mchose::device::enumerate_keyboards().unwrap().remove(0);
    let path = CString::new(target.path.as_str()).unwrap();
    let dev = api.open_path(path.as_c_str()).unwrap();
    dev.set_blocking_mode(false).unwrap();

    for (cmd, off, len) in [(0x03u8, 0u16, 56u8), (0x04, 0, 56), (0x08, 0x0800, 56)] {
        let packet = Ace68Codec::encode_read(cmd, off, len);
        let mut framed = vec![0u8; REPORT_SIZE + 1];
        framed[1..].copy_from_slice(&packet);
        println!(
            "send cmd {cmd:#04x} off {off:#06x} -> {:?}",
            dev.write(&framed)
        );
        for i in 0..3 {
            let mut buf = [0u8; REPORT_SIZE];
            match dev.read_timeout(&mut buf, 800) {
                Ok(0) => println!("  read {i}: timeout"),
                Ok(n) => {
                    println!("  read {i} ({n}B): {}", hex(&buf[..n]));
                    if buf[0] == 0xaa {
                        match Ace68Codec::decode_chunk(&buf, cmd, off) {
                            Ok(payload) => println!(
                                "    decoded {} bytes: {}",
                                payload.len(),
                                hex(&payload[..payload.len().min(24)])
                            ),
                            Err(e) => println!("    decode error: {e}"),
                        }
                    }
                }
                Err(e) => println!("  read {i}: err {e}"),
            }
        }
        println!();
    }
}

fn hex(b: &[u8]) -> String {
    b.iter()
        .take(40)
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
