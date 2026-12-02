use mchose::device::enumerate_keyboards;
use mchose::keyboard::{KeyboardClient, KeyboardCodec};
use mchose::models;
use mchose::transport::{HidFeatureTransport, HidTransport};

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

        // Try output-report transport first (standard WebHID sendReport path).
        println!("--- output report transport ---");
        let mut client = KeyboardClient::new(
            HidTransport::open(&device).expect("failed to open device"),
            KeyboardCodec::new(model.report_id),
        );
        // Try the UUID query first (as the real client does).
        println!("--- trying UUID query ---");
        match client.uuid() {
            Ok(uuid) => {
                println!("uuid: {:02x?}", uuid);
                // UUID worked, now try version
                match client.firmware_version() {
                    Ok(version) => println!("firmware: {version}"),
                    Err(error) => eprintln!("firmware query failed: {error}"),
                }
            }
            Err(error) => {
                eprintln!("uuid query failed: {error}");
                // Try version anyway
                match client.firmware_version() {
                    Ok(version) => println!("firmware: {version}"),
                    Err(error) => eprintln!("firmware query failed: {error}"),
                }
            }
        }

        // Try feature-report transport (used by some MCHOSE models like Z75).
        println!("--- feature report transport ---");
        let mut client = KeyboardClient::new(
            HidFeatureTransport::open(&device).expect("failed to open device"),
            KeyboardCodec::new(model.report_id),
        );
        match client.uuid() {
            Ok(uuid) => println!("uuid: {:02x?}", uuid),
            Err(error) => eprintln!("uuid query failed: {error}"),
        }
        match client.firmware_version() {
            Ok(version) => println!("firmware: {version}"),
            Err(error) => eprintln!("firmware query failed: {error}"),
        }
    }
}
