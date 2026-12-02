//! Brute-force handshake probe for the ACE68 V2 config interface.
//!
//! Sends the vendor's UUID frame (130, param 1) followed by the version frame
//! (130, param 2) across every plausible report ID, on both the output-report
//! and feature-report paths, and reports any bytes that come back.
//!
//! This is read-mostly: it writes vendor query frames only, never a config
//! write. Requires MCHOSE_ALLOW_PHYSICAL=1.

use mchose::device::enumerate_keyboards;
use mchose::protocol::PacketCodec;

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    let allow = std::env::var("MCHOSE_ALLOW_PHYSICAL").is_ok_and(|v| v == "1");
    if !allow {
        eprintln!("Set MCHOSE_ALLOW_PHYSICAL=1 to run this probe.");
        std::process::exit(1);
    }

    let devices = enumerate_keyboards().expect("enumerate failed");
    if devices.is_empty() {
        println!("no config interface found");
        return;
    }

    for dev in &devices {
        println!("== {} (iface {}) ==", dev.path, dev.interface_number);

        let api = match hidapi::HidApi::new() {
            Ok(a) => a,
            Err(e) => {
                eprintln!("hidapi init failed: {e}");
                return;
            }
        };
        let cpath = std::ffi::CString::new(dev.path.as_str()).unwrap();
        let handle = match api.open_path(cpath.as_c_str()) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("open failed: {e}");
                continue;
            }
        };

        // Frames the vendor client uses, in the order it uses them.
        let uuid = PacketCodec::new(0).encode_uuid_query().unwrap();
        let version = PacketCodec::new(0).encode_version_query().unwrap();
        let uuid_frame = &uuid[0];
        let version_frame = &version[0];

        let report_ids: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 19, 65, 77];

        for &rid in &report_ids {
            // Frame 1: UUID query, as the vendor sends it before anything else.
            let mut out = Vec::with_capacity(65);
            out.push(rid);
            out.extend_from_slice(uuid_frame);

            let w = handle.write(&out);
            print!("rid={rid:>3} uuid-write={:?}", w);
            let mut buf = vec![0u8; 65];
            match handle.read_timeout(&mut buf, 400) {
                Ok(0) => print!(" read=timeout"),
                Ok(n) => print!(" READ {n}B: {}", hex(&buf[..n.min(32)])),
                Err(e) => print!(" read-err={e}"),
            }
            println!();

            // Frame 2: version query.
            let mut out2 = Vec::with_capacity(65);
            out2.push(rid);
            out2.extend_from_slice(version_frame);
            let w2 = handle.write(&out2);
            print!("rid={rid:>3} ver-write={:?}", w2);
            let mut buf2 = vec![0u8; 65];
            match handle.read_timeout(&mut buf2, 400) {
                Ok(0) => print!(" read=timeout"),
                Ok(n) => print!(" READ {n}B: {}", hex(&buf2[..n.min(32)])),
                Err(e) => print!(" read-err={e}"),
            }
            println!();
        }

        // Feature path, one report id sweep, to confirm it stays rejected.
        for &rid in &[0u8, 6, 77] {
            let mut out = Vec::with_capacity(65);
            out.push(rid);
            out.extend_from_slice(version_frame);
            match handle.send_feature_report(&out) {
                Ok(()) => {
                    let mut buf = vec![0u8; 65];
                    match handle.get_feature_report(&mut buf) {
                        Ok(m) if m > 0 => {
                            println!("feat rid={rid} READ {m}B: {}", hex(&buf[..m.min(32)]))
                        }
                        Ok(_) => println!("feat rid={rid} feature-read empty"),
                        Err(e) => println!("feat rid={rid} feature-read err={e:?}"),
                    }
                }
                Err(e) => println!("feat rid={rid} send err={e:?}"),
            }
        }
    }
}
