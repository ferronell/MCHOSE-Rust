use thiserror::Error;

pub const PACKET_SIZE: usize = 63;
pub const HEADER_SIZE: usize = 6;
pub const CHECKSUM_INDEX: usize = 62;
pub const MAX_PAYLOAD: usize = CHECKSUM_INDEX - HEADER_SIZE;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum ProtocolError {
    #[error("packet is {actual} bytes; expected {expected}")]
    InvalidLength { expected: usize, actual: usize },
    #[error("packet checksum mismatch: expected {expected:#04x}, got {actual:#04x}")]
    Checksum { expected: u8, actual: u8 },
    #[error("packet sequence is incomplete")]
    IncompleteSequence,
    #[error("payload has {0} bytes; packet count exceeds 255")]
    PayloadTooLarge(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct PacketCodec {
    report_id: u8,
}

impl PacketCodec {
    pub const fn new(report_id: u8) -> Self {
        Self { report_id }
    }

    pub fn encode(
        self,
        command: u8,
        layer_header: u8,
        payload: &[u8],
    ) -> Result<Vec<Vec<u8>>, ProtocolError> {
        let packet_count = payload.len().div_ceil(MAX_PAYLOAD).max(1);
        if packet_count > u8::MAX as usize {
            return Err(ProtocolError::PayloadTooLarge(payload.len()));
        }
        let mut packets = Vec::with_capacity(packet_count);

        for index in 0..packet_count {
            let start = index * MAX_PAYLOAD;
            let end = (start + MAX_PAYLOAD).min(payload.len());
            let body = &payload[start..end];
            let mut packet = vec![0; PACKET_SIZE];
            packet[0] = command;
            packet[1] = self.report_id;
            packet[2] = layer_header;
            packet[3] = packet_count as u8;
            packet[4] = index as u8;
            packet[5] = body.len() as u8;
            packet[HEADER_SIZE..HEADER_SIZE + body.len()].copy_from_slice(body);
            packet[CHECKSUM_INDEX] = checksum(&packet[..CHECKSUM_INDEX]);
            packets.push(packet);
        }
        Ok(packets)
    }

    pub fn decode(self, packet: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        if packet.len() != PACKET_SIZE {
            return Err(ProtocolError::InvalidLength {
                expected: PACKET_SIZE,
                actual: packet.len(),
            });
        }
        let expected = checksum(&packet[..CHECKSUM_INDEX]);
        let actual = packet[CHECKSUM_INDEX];
        if actual != expected {
            return Err(ProtocolError::Checksum { expected, actual });
        }
        if packet[3] != 1 || packet[4] != 0 {
            return Err(ProtocolError::IncompleteSequence);
        }
        let length = packet[5] as usize;
        if length > MAX_PAYLOAD {
            return Err(ProtocolError::InvalidLength {
                expected: MAX_PAYLOAD,
                actual: length,
            });
        }
        Ok(packet[HEADER_SIZE..HEADER_SIZE + length].to_vec())
    }
}

fn checksum(packet: &[u8]) -> u8 {
    255u8.wrapping_sub(packet.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte)))
}
