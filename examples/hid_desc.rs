fn main() {
    let api = hidapi::HidApi::new().unwrap();
    for dev in api.device_list() {
        if dev.vendor_id() == 0x3837 && dev.product_id() == 0x3024 {
            let info = format!(
                "{} [mi={}] up={:04x} u={:04x}",
                dev.path().to_string_lossy(),
                dev.interface_number(),
                dev.usage_page(),
                dev.usage()
            );
            match api.open_path(dev.path()) {
                Ok(d) => {
                    let mut buf = [0u8; 512];
                    match d.get_report_descriptor(&mut buf) {
                        Ok(n) => println!("{info}\n  desc({})={:02x?}", n, &buf[..n]),
                        Err(e) => println!("{info}\n  desc err={e}"),
                    }
                }
                Err(e) => println!("{info}\n  open failed: {e}"),
            }
        }
    }
}
