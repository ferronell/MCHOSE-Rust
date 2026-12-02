use mchose::keyboard::{KeyboardClient, KeyboardCodec};
use mchose::transport::Emulator;

#[test]
fn keymap_round_trip_uses_the_emulator_and_reads_back_values() {
    let emulator = Emulator::new(0);
    let mut client = KeyboardClient::new(emulator, KeyboardCodec::new(0));
    client.write_keymap(0, 0, &[(10, 0x0000_0401)]).unwrap();
    let values = client.read_keymap(0, 0, &[10]).unwrap();
    assert_eq!(values, vec![(10, 0x0000_0401)]);
}
