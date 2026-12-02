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
    #[error("packet sequence has an unexpected order or count")]
    InvalidSequence,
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
            packet[1] = layer_header;
            packet[2] = 0;
            packet[3] = packet_count as u8;
            packet[4] = index as u8;
            packet[5] = body.len() as u8;
            packet[HEADER_SIZE..HEADER_SIZE + body.len()].copy_from_slice(body);
            packet[CHECKSUM_INDEX] = checksum(self.report_id, &packet[..CHECKSUM_INDEX]);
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
        let expected = checksum(self.report_id, &packet[..CHECKSUM_INDEX]);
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

    /// Reassemble a complete multi-packet response, validating order,
    /// count and every packet's checksum.
    pub fn decode_sequence(self, packets: &[Vec<u8>]) -> Result<Vec<u8>, ProtocolError> {
        let first = packets.first().ok_or(ProtocolError::IncompleteSequence)?;
        if first.len() != PACKET_SIZE {
            return Err(ProtocolError::InvalidLength {
                expected: PACKET_SIZE,
                actual: first.len(),
            });
        }
        let expected_count = first[3];
        if expected_count == 0 || packets.len() != expected_count as usize {
            return Err(ProtocolError::IncompleteSequence);
        }
        let mut payload = Vec::with_capacity(expected_count as usize * MAX_PAYLOAD);
        for (index, packet) in packets.iter().enumerate() {
            if packet.len() != PACKET_SIZE {
                return Err(ProtocolError::InvalidLength {
                    expected: PACKET_SIZE,
                    actual: packet.len(),
                });
            }
            let expected = checksum(self.report_id, &packet[..CHECKSUM_INDEX]);
            let actual = packet[CHECKSUM_INDEX];
            if actual != expected {
                return Err(ProtocolError::Checksum { expected, actual });
            }
            if packet[3] != expected_count || packet[4] as usize != index || packet[1] != first[1] {
                return Err(ProtocolError::InvalidSequence);
            }
            let length = packet[5] as usize;
            if length > MAX_PAYLOAD || 6 + length > CHECKSUM_INDEX {
                return Err(ProtocolError::InvalidLength {
                    expected: MAX_PAYLOAD,
                    actual: length,
                });
            }
            payload.extend_from_slice(&packet[HEADER_SIZE..HEADER_SIZE + length]);
        }
        Ok(payload)
    }

    /// Encode the UUID query. The vendor implementation overrides
    /// the payload length to 6 and writes the marker 108 into the checksum
    /// slot instead of the normal CRC.
    pub fn encode_uuid_query(self) -> Result<Vec<Vec<u8>>, ProtocolError> {
        let mut packets = self.encode(130, 1, &[])?;
        packets[0][5] = 6;
        packets[0][CHECKSUM_INDEX] = 108;
        Ok(packets)
    }

    /// Encode the firmware-version query. The vendor implementation overrides
    /// the payload length to 6 and writes the marker 107 into the checksum
    /// slot instead of the normal CRC.
    pub fn encode_version_query(self) -> Result<Vec<Vec<u8>>, ProtocolError> {
        let mut packets = self.encode(130, 2, &[])?;
        packets[0][5] = 6;
        packets[0][CHECKSUM_INDEX] = 107;
        Ok(packets)
    }

    /// Encode payload chunks aligned to a record size so a record never
    /// straddles a packet boundary.
    pub fn encode_aligned(
        self,
        command: u8,
        layer_header: u8,
        payload: &[u8],
        record_size: usize,
    ) -> Result<Vec<Vec<u8>>, ProtocolError> {
        if record_size == 0 || !payload.len().is_multiple_of(record_size) {
            return Err(ProtocolError::InvalidLength {
                expected: record_size,
                actual: payload.len(),
            });
        }
        let per_packet = (MAX_PAYLOAD / record_size).max(1) * record_size;
        let packet_count = payload.len().div_ceil(per_packet).max(1);
        if packet_count > u8::MAX as usize {
            return Err(ProtocolError::PayloadTooLarge(payload.len()));
        }
        let mut packets = Vec::with_capacity(packet_count);
        for index in 0..packet_count {
            let start = index * per_packet;
            let end = (start + per_packet).min(payload.len());
            let body = &payload[start..end];
            let mut packet = vec![0; PACKET_SIZE];
            packet[0] = command;
            packet[1] = layer_header;
            packet[2] = 0;
            packet[3] = packet_count as u8;
            packet[4] = index as u8;
            packet[5] = body.len() as u8;
            packet[HEADER_SIZE..HEADER_SIZE + body.len()].copy_from_slice(body);
            packet[CHECKSUM_INDEX] = checksum(self.report_id, &packet[..CHECKSUM_INDEX]);
            packets.push(packet);
        }
        Ok(packets)
    }
}

fn checksum(report_id: u8, packet: &[u8]) -> u8 {
    255u8.wrapping_sub(
        packet
            .iter()
            .fold(report_id, |sum, byte| sum.wrapping_add(*byte)),
    )
}
