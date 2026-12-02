//! Golden-byte tests for the ACE68 V2-III `0x55/0xAA` protocol.
//!
//! Every expected packet here is copied from a live capture of the vendor's own
//! web configurator (`re/hid-capture-full-connect.json`), never from this
//! crate's output. The checksum in particular is derived from real packets: it
//! covers bytes 4..64, and a payload-only sum makes the device answer `cserr`.

use mchose::ace68::{Ace68Codec, KeyRecord, LAYER_SIZE, MAX_KEY_COUNT, REPORT_SIZE};

/// Read request the vendor sent for layer 4 (`0x0800`), first chunk.
const VENDOR_READ_0800: &str = "55080040380008000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000";

/// The vendor's single-window write for key index 38 in layer 4 (offset 2162).
const VENDOR_WRITE_2162: &str = "5509008e3872080010004800000010001510000e00000010001110001d10001392000f10001810003010001b10004e0000001000331000521020001000491000";

fn hex(packet: &[u8; REPORT_SIZE]) -> String {
    packet.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> [u8; REPORT_SIZE] {
    let bytes: Vec<u8> = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect();
    let mut packet = [0u8; REPORT_SIZE];
    packet.copy_from_slice(&bytes);
    packet
}

#[test]
fn read_request_matches_the_vendor_packet() {
    let requests = Ace68Codec::keymap_read_requests(4).unwrap();
    assert_eq!(hex(&requests[0]), VENDOR_READ_0800);
}

#[test]
fn write_window_matches_the_vendor_packet() {
    // Rebuild the layer around the vendor's own write window, patch key 38 the
    // way the UI does, and require byte-identical output.
    let vendor = unhex(VENDOR_WRITE_2162);
    let mut layer = [0u8; LAYER_SIZE];
    let start = 2162 - 2048;
    layer[start..start + 56].copy_from_slice(&vendor[8..64]);

    let window = Ace68Codec::keymap_write_window(4, &layer, 38).unwrap();
    assert_eq!(window[5..7], [0x72, 0x08], "offset 2162");
    assert_eq!(window[4], 0x38, "56-byte window");
    assert_eq!(window[3], sum4(&window), "checksum covers bytes 4..64");
    assert_eq!(hex(&window), VENDOR_WRITE_2162);

    // Remapping key 38 changes exactly one record inside that window.
    Ace68Codec::set_key(&mut layer, 38, KeyRecord::media(0x00cd)).unwrap();
    assert_eq!(&layer[38 * 3..38 * 3 + 3], &[0x30, 0xcd, 0x00]);
    let updated = Ace68Codec::keymap_write_window(4, &layer, 38).unwrap();
    assert_eq!(&updated[8..11], &[0x30, 0xcd, 0x00]);
    assert_eq!(updated[3], sum4(&updated));
}

#[test]
fn checksum_is_not_the_payload_only_so_sums() {
    let packet = unhex(VENDOR_WRITE_2162);
    let payload_only = packet[8..8 + packet[4] as usize]
        .iter()
        .fold(0u8, |sum, b| sum.wrapping_add(*b));
    assert_ne!(
        packet[3], payload_only,
        "a payload-only sum is rejected as cserr"
    );
    assert_eq!(packet[3], sum4(&packet));
}

#[test]
fn play_pause_is_media_usage_0x00cd() {
    let record = KeyRecord::media(0x00cd);
    assert_eq!(record.to_bytes(), [0x30, 0xcd, 0x00]);
    assert_eq!(MAX_KEY_COUNT, 128);
    assert_eq!(LAYER_SIZE, 384);
}

#[test]
fn key_index_bounds_are_enforced() {
    let mut layer = [0u8; LAYER_SIZE];
    assert!(Ace68Codec::set_key(&mut layer, 200, KeyRecord::media(0x00cd)).is_err());
    assert!(Ace68Codec::keymap_write_window(4, &layer, 200).is_err());
    assert!(Ace68Codec::keymap_write_requests(4, &[0; 7]).is_err());
    assert!(Ace68Codec::keymap_read_requests(24).is_err());
}

#[test]
fn responses_are_checksum_checked() {
    let mut response = [0u8; REPORT_SIZE];
    response[0] = 0xaa;
    response[1] = 0x08;
    response[4] = 3;
    response[5] = 0x72;
    response[6] = 0x08;
    response[8..11].copy_from_slice(&[0x30, 0xcd, 0]);
    response[3] = sum4(&response);
    assert_eq!(
        Ace68Codec::decode_chunk(&response, 0x08, 0x0872).unwrap(),
        vec![0x30, 0xcd, 0]
    );

    // A payload-only checksum is exactly what the board calls `cserr`.
    response[3] = 0x30u8.wrapping_add(0xcd);
    assert!(Ace68Codec::decode_chunk(&response, 0x08, 0x0872).is_err());

    response[3] = sum4(&response);
    assert!(Ace68Codec::decode_chunk(&response, 0x08, 0x0800).is_err());
}

fn sum4(bytes: &[u8]) -> u8 {
    bytes[4..].iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}
