use mchose::keyboard::{KeyboardCodec, KeymapError};

#[test]
fn invalid_layer_is_rejected_instead_of_silently_masked() {
    let codec = KeyboardCodec::new(0);
    assert_eq!(
        codec.get_keymap(1, 8, &[17]),
        Err(KeymapError::InvalidLayer(8))
    );
    assert_eq!(
        codec.set_keymap(1, 8, &[]),
        Err(KeymapError::InvalidLayer(8))
    );
}

#[test]
fn keymap_response_decodes_multiple_records() {
    let codec = KeyboardCodec::new(0);
    let response = [17, 0, 1, 4, 0, 0, 24, 0, 0, 5, 0, 0];
    assert_eq!(
        codec.decode_keymap(&response),
        Ok(vec![(17, 0x401), (24, 0x500)])
    );
}

#[test]
fn oversized_payload_is_rejected() {
    let codec = KeyboardCodec::new(0);
    let entries = vec![(0, 0); 3000];
    assert_eq!(
        codec.set_keymap(0, 0, &entries),
        Err(KeymapError::Packet(
            mchose::protocol::ProtocolError::PayloadTooLarge(18000)
        ))
    );
}
