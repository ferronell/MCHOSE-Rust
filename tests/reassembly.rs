use mchose::protocol::{PacketCodec, ProtocolError};

#[test]
fn multi_packet_keymap_read_is_reassembled_in_order() {
    let codec = PacketCodec::new(5);
    let payload = (0..20)
        .flat_map(|position| {
            let position = position as u16;
            let value = position as u32 + 100;
            let mut record = position.to_le_bytes().to_vec();
            record.extend_from_slice(&value.to_le_bytes());
            record
        })
        .collect::<Vec<_>>();
    let packets = codec.encode(131, 0, &payload).unwrap();
    assert_eq!(packets.len(), 3);
    let decoded = codec.decode_sequence(&packets).unwrap();
    assert_eq!(decoded, payload);
}

#[test]
fn multi_packet_rejects_missing_or_out_of_order_packets() {
    let codec = PacketCodec::new(5);
    let packets = codec.encode(131, 0, &[0xaa; 120]).unwrap();
    let mut reversed = packets.clone();
    reversed.reverse();
    assert_eq!(
        codec.decode_sequence(&reversed),
        Err(ProtocolError::InvalidSequence)
    );
    let truncated = &packets[..packets.len() - 1];
    assert_eq!(
        codec.decode_sequence(truncated),
        Err(ProtocolError::IncompleteSequence)
    );
}

#[test]
fn oversized_length_byte_is_rejected() {
    let codec = PacketCodec::new(5);
    let mut packet = codec.encode(3, 0, &[1]).unwrap().remove(0);
    packet[5] = 200;
    packet[62] = 255u8.wrapping_sub(
        packet[..62]
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte)),
    );
    assert!(matches!(
        codec.decode(&packet),
        Err(ProtocolError::InvalidLength { .. })
    ));
}
