//! Raw ACE68 probe: try every Windows HID write mode and dump whatever arrives.
use std::ffi::CString;

fn main() {
    let api = hidapi::HidApi::new().unwrap();
    let target = mchose::device::enumerate_keyboards().unwrap().remove(0);
    println!("path: {}", target.path);
    let path = CString::new(target.path.as_str()).unwrap();
    let dev = api.open_path(path.as_c_str()).unwrap();
    println!("opened. nonblocking={:?}", dev.set_blocking_mode(false));

    let mut packet = [0u8; 64];
    packet[0] = 0x55;
    packet[1] = 0x03;
    packet[4] = 56;

    // Mode A: 65-byte buffer (leading report id 0)
    let mut a = vec![0u8; 65];
    a[1..].copy_from_slice(&packet);
    println!("A write(65) -> {:?}", dev.write(&a));
    dump(&dev, "A");

    // Mode B: 64-byte buffer
    println!("B write(64) -> {:?}", dev.write(&packet));
    dump(&dev, "B");

    // Mode C: feature report
    println!("C feature(65) -> {:?}", dev.send_feature_report(&a));
    dump(&dev, "C");

    // Mode D: feature 64
    println!("D feature(64) -> {:?}", dev.send_feature_report(&packet));
    dump(&dev, "D");

    // Mode E: get feature (some firmwares answer on the feature pipe)
    let mut buf = vec![0u8; 65];
    println!("E get_feature -> {:?}", dev.get_feature_report(&mut buf));
    println!("E bytes: {}", hex(&buf));
}

fn dump(dev: &hidapi::HidDevice, tag: &str) {
    let mut total = 0;
    for _ in 0..6 {
        let mut buf = [0u8; 64];
        match dev.read_timeout(&mut buf, 300) {
            Ok(0) => {}
            Ok(n) => {
                total += n;
                println!("  {tag} read {n}: {}", hex(&buf[..n]));
            }
            Err(e) => println!("  {tag} read err: {e}"),
        }
    }
    println!("  {tag} total bytes: {total}");
}

fn hex(b: &[u8]) -> String {
    b.iter()
        .take(32)
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}
