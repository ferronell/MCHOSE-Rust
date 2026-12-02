use mchose::device::enumerate_keyboards;
use mchose::keyboard::{KeyboardClient, KeyboardCodec};

fn main() {
    let allow_physical = std::env::var("MCHOSE_ALLOW_PHYSICAL").is_ok_and(|value| value == "1");
    if !allow_physical {
        eprintln!("Set MCHOSE_ALLOW_PHYSICAL=1 to use this tool with real devices.");
        std::process::exit(1);
    }

    let keyboards = enumerate_keyboards().expect("failed to enumerate keyboards");
    println!("{}", serde_json::to_string_pretty(&keyboards).unwrap());

    for device in keyboards {
        println!("opening {}...", device.path);
        let _client = KeyboardClient::new(
            mchose::transport::HidTransport::open(&device).expect("failed to open device"),
            KeyboardCodec::new(5),
        );
        println!("opened {}", device.model_id().unwrap_or("unknown"));
    }
}
