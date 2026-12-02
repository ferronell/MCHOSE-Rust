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
    dev.set_blocking_mode(false).unwrap();

    // Listen passively first
    println!("passive listen 2s...");
    let start = Instant::now();
    let mut buf = [0u8; 65];
    while start.elapsed() < Duration::from_millis(2000) {
        if let Ok(n) = dev.read_timeout(&mut buf, 100)
            && n > 0
        {
            println!("  passive read {n}: {:02x?}", &buf[..n]);
        }
    }
    println!("passive done");

    // Send a fwVersion QHW frame then listen 5s
    let mut body = vec![1u8, 3, 1, 1, 9, 0, 1, 0];
    let check = body[1..].iter().fold(0u8, |a, &b| a ^ b);
    body.push(check);
    body.resize(63, 0);
    let mut report = vec![0u8];
    report.extend_from_slice(&body);
    println!("write: {:02x?}", &report[..12]);
    println!("write ret: {:?}", dev.write(&report));

    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(5000) {
        match dev.read_timeout(&mut buf, 250) {
            Ok(n) if n > 0 => println!("  read {n}: {:02x?}", &buf[..n]),
            Ok(_) => {}
            Err(e) => {
                println!("  read err {e}");
                break;
            }
        }
    }
    println!("done");
}
