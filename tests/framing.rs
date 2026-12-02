use mchose::protocol::{PacketCodec, ProtocolError};

#[test]
fn single_remap_packet_matches_vendor_framing() {
    let codec = PacketCodec::new(0);
    let packets = codec.encode(3, 9, &[17, 0, 1, 4, 0, 0]).unwrap();

    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].len(), 63);
    assert_eq!(&packets[0][..7], &[3, 9, 0, 1, 0, 6, 17]);
    assert_eq!(packets[0][7..13], [0, 1, 4, 0, 0, 0]);
    assert_eq!(packets[0][62], 214);
}

#[test]
fn payload_is_split_into_56_byte_chunks() {
    let codec = PacketCodec::new(0);
    let packets = codec.encode(3, 0, &[0xaa; 57]).unwrap();

    assert_eq!(packets.len(), 2);
    assert_eq!(packets[0][3], 2);
    assert_eq!(packets[0][4], 0);
    assert_eq!(packets[0][5], 56);
    assert_eq!(packets[1][4], 1);
    assert_eq!(packets[1][5], 1);
    assert_eq!(packets[1][6], 0xaa);
    assert!(packets[0][6..62].iter().all(|byte| *byte == 0xaa));
    assert!(packets[1][7..62].iter().all(|byte| *byte == 0));
}

#[test]
fn zero_length_packet_is_supported_for_device_queries() {
    let codec = PacketCodec::new(0);
    let packets = codec.encode(130, 2, &[]).unwrap();
    assert_eq!(&packets[0][..6], &[130, 2, 0, 1, 0, 0]);
}

#[test]
fn version_query_uses_the_vendor_marker_override() {
    let codec = PacketCodec::new(0);
    let packets = codec.encode_version_query().unwrap();
    assert_eq!(&packets[0][..7], &[130, 2, 0, 1, 0, 6, 0]);
    assert_eq!(packets[0][62], 107);
}

#[test]
fn invalid_checksum_is_rejected() {
    let codec = PacketCodec::new(0);
    let mut packet = codec.encode(3, 0, &[1]).unwrap().remove(0);
    packet[62] ^= 1;
    assert!(matches!(
        codec.decode(&packet),
        Err(ProtocolError::Checksum { .. })
    ));
}
