use mchose::KeyboardCodec;

#[test]
fn protocol_encoder_is_available_to_external_users() {
    assert!(KeyboardCodec::new(0).get_keymap(0, 0, &[]).is_ok());
}
