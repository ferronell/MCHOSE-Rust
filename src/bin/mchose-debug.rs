use mchose::device::MCHOSE_VENDOR_ID;

fn main() {
    let api = hidapi::HidApi::new().expect("failed to init HID");
    for device in api.device_list() {
        let vendor = device.vendor_id();
        let product = device.product_id();
        let usage_page = device.usage_page();
        let usage = device.usage();
        let name = device.product_string().unwrap_or("?");
        let path = device.path().to_string_lossy();
        if vendor == MCHOSE_VENDOR_ID {
            println!(
                "MCHOSE: vid={vendor:04x} pid={product:04x} usage_page={usage_page:04x} usage={usage:04x} name={name:?} path={path}"
            );
        }
    }
}
