use mchose::device::enumerate_keyboards;
use mchose::keyboard::{KeyboardClient, KeyboardCodec};
use mchose::models;

fn main() {
    let allow_physical = std::env::var("MCHOSE_ALLOW_PHYSICAL").is_ok_and(|value| value == "1");
    if !allow_physical {
        eprintln!("Set MCHOSE_ALLOW_PHYSICAL=1 to use this tool with real devices.");
        std::process::exit(1);
    }

    let keyboards = enumerate_keyboards().expect("failed to enumerate keyboards");
    println!("{}", serde_json::to_string_pretty(&keyboards).unwrap());

    for device in keyboards {
        let Some(model) = models::by_usb_ids(device.vendor_id, device.product_id) else {
            println!("skipping unrecognized device {}", device.path);
            continue;
        };
        println!("opening {} ({})...", device.path, model.display_name);
        let mut client = KeyboardClient::new(
            mchose::transport::HidTransport::open(&device).expect("failed to open device"),
            KeyboardCodec::new(model.report_id),
        );
        match client.firmware_version() {
            Ok(version) => println!("firmware: {version}"),
            Err(error) => eprintln!("firmware query failed: {error}"),
        }
    }
}
