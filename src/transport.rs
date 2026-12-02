use crate::device::DeviceInfo;
use crate::protocol::{PACKET_SIZE, PacketCodec};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum TransportError {
    #[error("report is {0} bytes; expected 63")]
    InvalidReportLength(usize),
    #[error("unsupported emulated command {0}")]
    UnsupportedCommand(u8),
    #[error(transparent)]
    Protocol(#[from] crate::protocol::ProtocolError),
    #[error("HID error: {0}")]
    Hid(String),
    #[error("device disconnected")]
    Disconnected,
}

pub trait Transport {
    fn exchange(&mut self, packets: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, TransportError>;
}

#[derive(Debug)]
pub struct Emulator {
    codec: PacketCodec,
    sent_packets: Vec<Vec<u8>>,
    keymaps: HashMap<(u8, u16), u32>,
}

impl Emulator {
    pub fn new(report_id: u8) -> Self {
        Self {
            codec: PacketCodec::new(report_id),
            sent_packets: Vec::new(),
            keymaps: HashMap::new(),
        }
    }

    pub const fn codec(&self) -> PacketCodec {
        self.codec
    }

    pub fn sent_packets(&self) -> &[Vec<u8>] {
        &self.sent_packets
    }
}

impl Transport for Emulator {
    fn exchange(&mut self, packets: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, TransportError> {
        let mut responses = Vec::with_capacity(packets.len());
        for packet in packets {
            if packet.len() != PACKET_SIZE {
                return Err(TransportError::InvalidReportLength(packet.len()));
            }
            let command = packet[0];
            let header = packet[1];
            let length = packet[5] as usize;
            if length > crate::protocol::MAX_PAYLOAD || 6 + length > crate::protocol::CHECKSUM_INDEX
            {
                return Err(TransportError::InvalidReportLength(length));
            }
            let response = match command {
                130 if header == 2 => self.codec.encode(130, header, &[107]),
                3 => {
                    for record in packet[6..6 + length].as_chunks::<6>().0.iter() {
                        let position = u16::from_le_bytes([record[0], record[1]]);
                        let value =
                            u32::from_le_bytes([record[2], record[3], record[4], record[5]]);
                        self.keymaps.insert((header >> 2, position), value);
                    }
                    self.codec.encode(3, header, &[])
                }
                131 => {
                    let mut response = Vec::new();
                    for position in packet[6..6 + length].as_chunks::<2>().0.iter() {
                        let position = u16::from_le_bytes([position[0], position[1]]);
                        let value = self
                            .keymaps
                            .get(&(header >> 2, position))
                            .copied()
                            .unwrap_or(0);
                        response.extend_from_slice(&position.to_le_bytes());
                        response.extend_from_slice(&value.to_le_bytes());
                    }
                    self.codec.encode(131, header, &response)
                }
                _ => return Err(TransportError::UnsupportedCommand(command)),
            };
            self.sent_packets.push(packet);
            responses.extend(response?);
        }
        Ok(responses)
    }
}

#[derive(Debug)]
pub struct HidTransport {
    device: hidapi::HidDevice,
}

impl HidTransport {
    /// Open an already identified vendor interface. This performs no writes.
    pub fn open(info: &DeviceInfo) -> Result<Self, TransportError> {
        let api = hidapi::HidApi::new().map_err(|error| TransportError::Hid(error.to_string()))?;
        let device = api
            .open_path(
                std::ffi::CString::new(info.path.as_str())
                    .map_err(|error| TransportError::Hid(error.to_string()))?
                    .as_c_str(),
            )
            .map_err(|error| TransportError::Hid(error.to_string()))?;
        Ok(Self { device })
    }
}

impl Transport for HidTransport {
    fn exchange(&mut self, packets: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, TransportError> {
        let mut responses = Vec::with_capacity(packets.len());
        for packet in packets {
            if packet.len() != PACKET_SIZE {
                return Err(TransportError::InvalidReportLength(packet.len()));
            }
            let mut report = Vec::with_capacity(PACKET_SIZE + 1);
            report.push(0);
            report.extend_from_slice(&packet);
            let written = self
                .device
                .write(&report)
                .map_err(|error| TransportError::Hid(error.to_string()))?;
            if written == 0 {
                return Err(TransportError::Disconnected);
            }
            let mut response = vec![0; PACKET_SIZE];
            let read = self
                .device
                .read_timeout(&mut response, 1000)
                .map_err(|error| TransportError::Hid(error.to_string()))?;
            if read == 0 {
                return Err(TransportError::Disconnected);
            }
            responses.push(response);
        }
        Ok(responses)
    }
}

/// Transport that uses Feature reports instead of Output reports.
/// Some MCHOSE models (e.g. Z75) require Feature report reads.
pub struct HidFeatureTransport {
    device: hidapi::HidDevice,
}

impl HidFeatureTransport {
    pub fn open(info: &DeviceInfo) -> Result<Self, TransportError> {
        let api = hidapi::HidApi::new().map_err(|error| TransportError::Hid(error.to_string()))?;
        let device = api
            .open_path(
                std::ffi::CString::new(info.path.as_str())
                    .map_err(|error| TransportError::Hid(error.to_string()))?
                    .as_c_str(),
            )
            .map_err(|error| TransportError::Hid(error.to_string()))?;
        Ok(Self { device })
    }
}

impl Transport for HidFeatureTransport {
    fn exchange(&mut self, packets: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, TransportError> {
        let mut responses = Vec::with_capacity(packets.len());
        for packet in packets {
            if packet.len() != PACKET_SIZE {
                return Err(TransportError::InvalidReportLength(packet.len()));
            }
            let mut report = Vec::with_capacity(PACKET_SIZE + 1);
            report.push(0);
            report.extend_from_slice(&packet);
            self.device
                .send_feature_report(&report)
                .map_err(|error| TransportError::Hid(error.to_string()))?;
            let mut response = vec![0; PACKET_SIZE + 1];
            let read = self
                .device
                .get_feature_report(&mut response)
                .map_err(|error| TransportError::Hid(error.to_string()))?;
            if read == 0 {
                return Err(TransportError::Disconnected);
            }
            responses.push(response[1..].to_vec());
        }
        Ok(responses)
    }
}
