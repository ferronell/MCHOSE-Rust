use std::time::{Duration, Instant};

fn frame(command: u16, data: &[u8], sequence: u8, max_len: usize) -> Vec<u8> {
    let mut body = Vec::new();
    body.push(1u8); // version
    body.push(3u8); // flags
    body.push(data.len() as u8);
    body.extend_from_slice(&command.to_le_bytes());
    body.push(0); // bizCode
    body.push(sequence);
    body.extend_from_slice(data);
    let check = body[1..].iter().fold(0u8, |a, &b| a ^ b);
    body.push(check);
    body.resize(max_len, 0);
    body
}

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

    for report_id in [0u8, 77] {
        for (name, cmd, data) in [
            ("fwVersion", 2305u16, vec![0u8]),
            ("baseInfo", 2304u16, vec![]),
        ] {
            let max_len = 63usize;
            let body = frame(cmd, &data, 1, max_len);
            let mut report = Vec::with_capacity(max_len + 1);
            report.push(report_id);
            report.extend_from_slice(&body);
            println!(
                "{name} rid={report_id} len={} tx={:02x?}",
                report.len(),
                &report[..12.min(report.len())]
            );
            match dev.write(&report) {
                Ok(n) => println!("  write ok {n}"),
                Err(e) => {
                    println!("  write err {e}");
                    continue;
                }
            }
            let start = Instant::now();
            let mut buf = [0u8; 65];
            while start.elapsed() < Duration::from_millis(1500) {
                match dev.read_timeout(&mut buf, 200) {
                    Ok(n) if n > 0 => {
                        println!("  read {n}: {:02x?}", &buf[..n]);
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        println!("  read err {e}");
                        break;
                    }
                }
            }
        }
    }
}
