use std::time::{Duration, Instant};

fn main() {
    let api = hidapi::HidApi::new().unwrap();
    let info = api
        .device_list()
        .find(|d| {
            d.vendor_id() == 0x3837
                && d.product_id() == 0x3024
                && d.usage_page() == 1
                && d.usage() == 0
        })
        .expect("config interface not found");
    let dev = api.open_path(info.path()).expect("open failed");
    // Use BLOCKING mode this time (default hidapi behavior)
    dev.set_blocking_mode(true).unwrap();

    // Exact vendor encodeGetVersion bytes (verified byte-identical via eval-classE.js)
    let mut packet = [0u8; 63];
    packet[0] = 130;
    packet[1] = 2;
    packet[3] = 1;
    packet[5] = 6;
    packet[62] = 107;
    let mut report = vec![0u8];
    report.extend_from_slice(&packet);
    println!("write ret: {:?}", dev.write(&report));

    // Blocking read with 3s timeout
    let mut buf = [0u8; 65];
    println!("blocking read...");
    match dev.read_timeout(&mut buf, 3000) {
        Ok(n) => println!("read {n}: {:02x?}", &buf[..n.min(65)]),
        Err(e) => println!("read err {e}"),
    }

    // Try a second read in case the first is stale
    match dev.read_timeout(&mut buf, 1000) {
        Ok(n) if n > 0 => println!("read2 {n}: {:02x?}", &buf[..n.min(65)]),
        Ok(_) => println!("read2 empty"),
        Err(e) => println!("read2 err {e}"),
    }
    let _ = Instant::now();
    let _ = Duration::ZERO;
}
