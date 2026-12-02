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

    for special in [true, false] {
        let mut packet = [0u8; 63];
        packet[0] = 130;
        packet[1] = 2;
        packet[3] = 1;
        packet[5] = if special { 6 } else { 0 };
        packet[62] = if special {
            107
        } else {
            255u8.wrapping_sub(packet[..62].iter().fold(0u8, |a, &b| a.wrapping_add(b)))
        };
        let mut report = Vec::with_capacity(65);
        report.push(0);
        report.extend_from_slice(&packet);
        report.push(0); // pad to the descriptor's 64-byte output report + report ID
        println!(
            "special={special} len={} tx={:02x?}",
            report.len(),
            &report[..10]
        );
        match dev.write(&report) {
            Ok(n) => println!("write ok {n}"),
            Err(e) => {
                println!("write err {e}");
                continue;
            }
        }
        let start = Instant::now();
        let mut buf = [0u8; 65];
        while start.elapsed() < Duration::from_millis(3000) {
            match dev.read_timeout(&mut buf, 200) {
                Ok(n) if n > 0 => {
                    println!("read {n}: {:02x?}", &buf[..n]);
                    break;
                }
                Ok(_) => {}
                Err(e) => {
                    println!("read err {e}");
                    break;
                }
            }
        }
    }
}
