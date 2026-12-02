use mchose::keyboard::{KeyboardClient, KeyboardCodec};
use mchose::transport::Emulator;

#[test]
fn multi_packet_keymap_round_trip_preserves_all_records() {
    let entries = (0..20)
        .map(|position| (position as u16, 0x0000_0400 + position as u32))
        .collect::<Vec<_>>();
    let mut client = KeyboardClient::new(Emulator::new(0), KeyboardCodec::new(0));
    client.write_keymap(0, 0, &entries).unwrap();
    let values = client
        .read_keymap(
            0,
            0,
            &entries
                .iter()
                .map(|(position, _)| *position)
                .collect::<Vec<_>>(),
        )
        .unwrap();
    assert_eq!(values, entries);
}

#[test]
fn malformed_inbound_length_returns_error_not_panic() {
    use mchose::transport::{Transport, TransportError};
    let mut emulator = Emulator::new(0);
    let mut packet = emulator.codec().encode(131, 0, &[1, 0]).unwrap().remove(0);
    packet[5] = 200;
    assert!(matches!(
        emulator.exchange(vec![packet]),
        Err(TransportError::InvalidReportLength(200))
    ));
}
