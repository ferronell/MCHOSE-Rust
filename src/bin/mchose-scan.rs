fn main() {
    match mchose::device::enumerate_keyboards() {
        Ok(devices) => match serde_json::to_string_pretty(&devices) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("failed to serialize device information: {error}");
                std::process::exit(1);
            }
        },
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
