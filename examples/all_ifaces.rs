use std::time::{Duration, Instant};

fn main() {
    let api = hidapi::HidApi::new().unwrap();
    let paths: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == 0x3837 && d.product_id() == 0x3024)
        .map(|d| {
            (
                d.path().to_string_lossy().into_owned(),
                d.interface_number(),
                d.usage_page(),
                d.usage(),
            )
        })
        .collect();

    for (path, mi, up, u) in paths {
        let Ok(dev) = api.open_path(std::ffi::CString::new(path.clone()).unwrap().as_c_str())
        else {
            println!("mi={mi} up={up:04x} u={u:04x}: open failed");
            continue;
        };
        dev.set_blocking_mode(false).unwrap();

        // class-E version query: cmd=130 param=2 len=6 checksum-slot=107, report id 0
        let mut packet = [0u8; 63];
        packet[0] = 130;
        packet[1] = 2;
        packet[3] = 1;
        packet[5] = 6;
        packet[62] = 107;
        let mut report = vec![0u8];
        report.extend_from_slice(&packet);
        let w = dev.write(&report);

        let mut got = None;
        let start = Instant::now();
        let mut buf = [0u8; 65];
        while start.elapsed() < Duration::from_millis(800) {
            if let Ok(n) = dev.read_timeout(&mut buf, 100)
                && n > 0
            {
                got = Some((n, buf[..n].to_vec()));
                break;
            }
        }
        println!("mi={mi} up={up:04x} u={u:04x}: write={w:?} read={got:?}");
    }
}
