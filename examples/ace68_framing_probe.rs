//! Careful ACE68 framing probe: flush stale reports, then query and dump.
use std::ffi::CString;

fn main() {
    let api = hidapi::HidApi::new().unwrap();
    let target = mchose::device::enumerate_keyboards().unwrap().remove(0);
    let path = CString::new(target.path.as_str()).unwrap();
    let dev = api.open_path(path.as_c_str()).unwrap();
    dev.set_blocking_mode(false).unwrap();

    // Drain anything pending.
    let mut drain = 0;
    loop {
        let mut buf = [0u8; 64];
        match dev.read_timeout(&mut buf, 100) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                drain += 1;
                println!("drained {n}: {}", hex(&buf[..n]));
            }
        }
        if drain > 20 {
            break;
        }
    }
    println!("drained {drain} stale reports\n");

    for (cmd, len) in [(0x03u8, 56u8), (0x04, 56)] {
        send(&dev, cmd, 0, len);
        println!("--- cmd {cmd:#04x} ---");
        for i in 0..4 {
            let mut buf = [0u8; 64];
            match dev.read_timeout(&mut buf, 700) {
                Ok(0) => println!("  read {i}: (timeout)"),
                Ok(n) => println!("  read {i} ({n}B): {}", hex(&buf[..n])),
                Err(e) => println!("  read {i}: err {e}"),
            }
        }
        println!();
    }
}

fn send(dev: &hidapi::HidDevice, cmd: u8, offset: u16, len: u8) {
    let mut packet = [0u8; 64];
    packet[0] = 0x55;
    packet[1] = cmd;
    packet[4] = len;
    packet[5..7].copy_from_slice(&offset.to_le_bytes());
    let mut framed = vec![0u8; 65];
    framed[1..].copy_from_slice(&packet);
    let r = dev.write(&framed);
    println!("send cmd {cmd:#04x} off {offset:#06x} len {len} -> {r:?}");
}

fn hex(b: &[u8]) -> String {
    let head: String = b
        .iter()
        .take(40)
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(" ");
    let printable: String = b[8..b.len().min(48)]
        .iter()
        .map(|c| {
            if (0x20..0x7f).contains(c) {
                *c as char
            } else {
                '.'
            }
        })
        .collect();
    format!("{head}   |{printable}|")
}
