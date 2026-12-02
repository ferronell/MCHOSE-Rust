//! ACE68 V2-III physical config tool (0x55/0xAA protocol).
//!
//! Read-only by default. Writes require MCHOSE_ALLOW_PHYSICAL=1.
//!
//!   cargo run --bin mchose-ace68 -- info
//!   cargo run --bin mchose-ace68 -- dump <layer>
//!   MCHOSE_ALLOW_PHYSICAL=1 cargo run --bin mchose-ace68 -- remap <layer> <key-index> <binding>
//!     binding: playpause | next | prev | stop | mute | volup | voldown | basic:<usage-hex>
//!
//! Example (5 key -> Play/Pause on the Win Default layer):
//!   MCHOSE_ALLOW_PHYSICAL=1 cargo run --bin mchose-ace68 -- remap 4 38 playpause

use mchose::ace68::{Ace68Hid, KeyRecord};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = run(&args);
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let command = args.first().map(String::as_str).unwrap_or("info");
    match command {
        "info" => {
            let hid = Ace68Hid::open()?;
            println!("build info: {}", hid.build_info()?);
        }
        "dump" => {
            let layer: u8 = args.get(1).ok_or("usage: dump <layer>")?.parse()?;
            let hid = Ace68Hid::open()?;
            let data = hid.read_layer(layer)?;
            for (index, record) in data.chunks_exact(3).enumerate() {
                if record != [0, 0, 0] {
                    println!(
                        "key {index:3}: {:02x} {:02x} {:02x}",
                        record[0], record[1], record[2]
                    );
                }
            }
        }
        "remap" => {
            let layer: u8 = args
                .get(1)
                .ok_or("usage: remap <layer> <key-index> <binding>")?
                .parse()?;
            let key: usize = args
                .get(2)
                .ok_or("usage: remap <layer> <key-index> <binding>")?
                .parse()?;
            let binding = args
                .get(3)
                .ok_or("usage: remap <layer> <key-index> <binding>")?;
            let record = parse_binding(binding)?;
            let hid = Ace68Hid::open()?;
            hid.remap_key(layer, key, record)?;
            println!(
                "layer {layer} key {key} -> {:02x} {:02x} {:02x} (read-back verified)",
                record.key_type, record.code1, record.code2
            );
        }
        other => return Err(format!("unknown command {other:?}; use info|dump|remap").into()),
    }
    Ok(())
}

fn parse_binding(text: &str) -> Result<KeyRecord, Box<dyn std::error::Error>> {
    let record = match text {
        "playpause" => KeyRecord::media(0x00cd),
        "stop" => KeyRecord::media(0x00b7),
        "next" => KeyRecord::media(0x00b5),
        "prev" => KeyRecord::media(0x00b6),
        "mute" => KeyRecord::media(0x00e2),
        "volup" => KeyRecord::media(0x00e9),
        "voldown" => KeyRecord::media(0x00ea),
        _ if text.starts_with("basic:") => {
            let usage = u8::from_str_radix(text.trim_start_matches("basic:"), 16)?;
            KeyRecord::basic(usage, 0)
        }
        _ => return Err(format!("unknown binding {text:?}").into()),
    };
    Ok(record)
}
