use mchose::transport::{Emulator, Transport, TransportError};

#[test]
fn emulator_returns_a_valid_version_response() {
    let mut emulator = Emulator::new(0);
    let request = emulator.codec().encode(130, 2, &[]).unwrap();
    let response = emulator.exchange(request).unwrap();

    assert_eq!(response[0][0], 130);
    assert_eq!(response[0][1], 2);
    assert_eq!(response[0][2], 0);
    assert_eq!(response[0][5], 1);
    assert_eq!(response[0][6], 107);
}

#[test]
fn emulator_rejects_unframed_reports() {
    let mut emulator = Emulator::new(0);
    assert_eq!(
        emulator.exchange(vec![vec![0; 3]]),
        Err(TransportError::InvalidReportLength(3))
    );
}

#[test]
fn emulator_records_reports_for_golden_packet_testing() {
    let mut emulator = Emulator::new(0);
    let request = emulator.codec().encode(3, 0, &[1, 2]).unwrap();
    emulator.exchange(request.clone()).unwrap();
    assert_eq!(emulator.sent_packets(), &[request.concat()]);
}
