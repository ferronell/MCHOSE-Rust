use crate::protocol::{PacketCodec, ProtocolError as PacketError};
use crate::transport::Transport;
use thiserror::Error;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum KeymapError {
    #[error("layer {0} is invalid; supported layer values are 0 through 7")]
    InvalidLayer(u8),
    #[error("keymap response contains {0} bytes, not a whole number of 6-byte records")]
    MalformedKeymap(usize),
    #[error(transparent)]
    Packet(#[from] PacketError),
    #[error("transport error: {0}")]
    Transport(String),
}

#[derive(Clone, Copy, Debug)]
pub struct KeyboardCodec {
    packets: PacketCodec,
}

impl KeyboardCodec {
    pub const fn new(report_id: u8) -> Self {
        Self {
            packets: PacketCodec::new(report_id),
        }
    }

    pub fn get_keymap(
        self,
        position: u8,
        layer: u8,
        positions: &[u16],
    ) -> Result<Vec<Vec<u8>>, KeymapError> {
        let header = layer_header(position, layer)?;
        let mut payload = Vec::with_capacity(positions.len() * 2);
        for position in positions {
            payload.extend_from_slice(&position.to_le_bytes());
        }
        Ok(self.packets.encode_aligned(131, header, &payload, 2)?)
    }

    pub fn set_keymap(
        self,
        position: u8,
        layer: u8,
        entries: &[(u16, u32)],
    ) -> Result<Vec<Vec<u8>>, KeymapError> {
        let header = layer_header(position, layer)?;
        let mut payload = Vec::with_capacity(entries.len() * 6);
        for &(position, value) in entries {
            payload.extend_from_slice(&position.to_le_bytes());
            payload.extend_from_slice(&value.to_le_bytes());
        }
        Ok(self.packets.encode_aligned(3, header, &payload, 6)?)
    }

    pub fn decode_keymap(self, records: &[u8]) -> Result<Vec<(u16, u32)>, KeymapError> {
        if !records.len().is_multiple_of(6) {
            return Err(KeymapError::MalformedKeymap(records.len()));
        }
        Ok(records
            .as_chunks::<6>()
            .0
            .iter()
            .map(|record| {
                (
                    u16::from_le_bytes([record[0], record[1]]),
                    u32::from_le_bytes([record[2], record[3], record[4], record[5]]),
                )
            })
            .collect())
    }
}

pub struct KeyboardClient<T: Transport> {
    transport: T,
    codec: KeyboardCodec,
}

impl<T: Transport> KeyboardClient<T> {
    pub fn new(transport: T, codec: KeyboardCodec) -> Self {
        Self { transport, codec }
    }

    pub fn device_info(&self) -> Option<&crate::device::DeviceInfo> {
        None
    }

    pub fn firmware_version(&mut self) -> Result<u8, KeymapError> {
        let packets = self.codec.packets.encode_version_query()?;
        let responses = self
            .transport
            .exchange(packets)
            .map_err(|error| KeymapError::Transport(error.to_string()))?;
        responses
            .first()
            .map(|packet| packet[6])
            .ok_or_else(|| KeymapError::Transport("empty version response".into()))
    }

    /// Query the device UUID. This must be called before other commands
    /// as part of the vendor's connection handshake.
    pub fn uuid(&mut self) -> Result<Vec<u8>, KeymapError> {
        let packets = self.codec.packets.encode_uuid_query()?;
        let responses = self
            .transport
            .exchange(packets)
            .map_err(|error| KeymapError::Transport(error.to_string()))?;
        responses
            .first()
            .map(|packet| packet[6..6 + packet[5] as usize].to_vec())
            .ok_or_else(|| KeymapError::Transport("empty UUID response".into()))
    }

    pub fn write_keymap(
        &mut self,
        position: u8,
        layer: u8,
        entries: &[(u16, u32)],
    ) -> Result<(), KeymapError> {
        let packets = self.codec.set_keymap(position, layer, entries)?;
        self.transport
            .exchange(packets)
            .map_err(|error| KeymapError::Transport(error.to_string()))?;
        Ok(())
    }

    pub fn read_keymap(
        &mut self,
        position: u8,
        layer: u8,
        positions: &[u16],
    ) -> Result<Vec<(u16, u32)>, KeymapError> {
        let packets = self.codec.get_keymap(position, layer, positions)?;
        let responses = self
            .transport
            .exchange(packets)
            .map_err(|error| KeymapError::Transport(error.to_string()))?;
        let payload = self
            .codec
            .packets
            .decode_sequence(&responses)
            .map_err(|error| KeymapError::Transport(error.to_string()))?;
        if payload.is_empty() && !positions.is_empty() {
            return Err(KeymapError::Transport("empty keymap response".into()));
        }
        self.codec.decode_keymap(&payload)
    }
}

fn layer_header(position: u8, layer: u8) -> Result<u8, KeymapError> {
    if layer > 7 {
        return Err(KeymapError::InvalidLayer(layer));
    }
    Ok((position & 3) | (layer << 2))
}
