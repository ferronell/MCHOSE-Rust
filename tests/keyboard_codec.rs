use mchose::keyboard::{KeyboardCodec, KeymapError};

#[test]
fn keymap_read_command_matches_vendor_report() {
    let codec = KeyboardCodec::new(5);
    let packets = codec.get_keymap(1, 2, &[17, 24]).unwrap();
    assert_eq!(packets[0][0], 131);
    assert_eq!(packets[0][2], 9);
    assert_eq!(&packets[0][6..10], &[17, 0, 24, 0]);
}

#[test]
fn keymap_write_command_uses_report_three() {
    let codec = KeyboardCodec::new(5);
    let packets = codec.set_keymap(1, 2, &[(17, 0x0000_0401)]).unwrap();
    assert_eq!(packets[0][0], 3);
    assert_eq!(packets[0][2], 9);
    assert_eq!(&packets[0][6..12], &[17, 0, 1, 4, 0, 0]);
}

#[test]
fn malformed_keymap_response_is_rejected() {
    let codec = KeyboardCodec::new(5);
    assert!(matches!(
        codec.decode_keymap(&[1, 2]),
        Err(KeymapError::MalformedKeymap(2))
    ));
}
