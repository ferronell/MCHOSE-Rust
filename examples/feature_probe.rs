use std::time::Duration;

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
    dev.set_blocking_mode(true).unwrap();

    let mut packet = [0u8; 63];
    packet[0] = 130;
    packet[1] = 2;
    packet[3] = 1;
    packet[5] = 6;
    packet[62] = 107;
    let mut report = vec![0u8];
    report.extend_from_slice(&packet);

    // Try feature report path
    match dev.send_feature_report(&report) {
        Ok(_) => println!("send_feature_report ok"),
        Err(e) => println!("send_feature_report err {e}"),
    }
    let mut buf = [0u8; 65];
    buf[0] = 0;
    match dev.get_feature_report(&mut buf) {
        Ok(n) => println!("get_feature_report {n}: {:02x?}", &buf[..n.min(65)]),
        Err(e) => println!("get_feature_report err {e}"),
    }
    // Then try a normal read anyway
    match dev.read_timeout(&mut buf, 1000) {
        Ok(n) if n > 0 => println!("read {n}: {:02x?}", &buf[..n.min(65)]),
        Ok(_) => println!("read empty"),
        Err(e) => println!("read err {e}"),
    }
    let _ = Duration::ZERO;
}
