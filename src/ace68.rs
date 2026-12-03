//! ACE68 V2-III configuration protocol (64-byte `0x55`/`0xAA` reports).
//!
//! Verified against the vendor WebHID app (`www.mchose.com.cn/cizhou`, chunk
//! `1266-*.js`, class T/P) and live captures in `re/`.
//!
//! - OUT `[0]=0x55 [1]=cmd [2]=0 [3]=sum(payload)&0xff [4]=len [5..7]=offset LE [7]=0 [8..]=payload`
//! - IN  `[0]=0xaa [1]=cmd [2]=0 [3]=sum(payload)&0xff [4]=len [5..7]=offset LE [7]=0 [8..]=payload`
//! - Keymap read: cmd `0x08`, layer stride 512, 3 bytes/key `[type, code1, code2]`
//! - Keymap write: cmd `0x09`, full 56-byte chunks, record-aligned (54), last chunk
//!   re-anchored to end at the layer's last byte (vendor `_simpleFullSendCommand`).
//! - Play/Pause = `[0x30, 0xcd, 0x00]` (type 0x30 media, consumer usage 0x00cd).

use crate::advanced::{
    DKS_AREA_SIZE as DKS_AREA, MT_AREA_SIZE as MT_AREA, TGL_AREA_SIZE as TGL_AREA,
};
use thiserror::Error;

pub const REPORT_SIZE: usize = 64;
pub const CHUNK_SIZE: usize = 56;
pub const KEY_RECORD_SIZE: usize = 3;
pub const LAYER_STRIDE: u16 = 512;
/// Keys the firmware addresses per layer (the UI model has 69 physical positions;
/// the firmware area is sized for the largest layout on this MCU).
pub const MAX_KEY_COUNT: usize = 128;
pub const LAYER_SIZE: usize = MAX_KEY_COUNT * KEY_RECORD_SIZE; // 384

/// `setUserKey` key type: plain keyboard key (modifier bits live in code2).
pub const KEY_TYPE_BASIC: u8 = 0x10;
/// `setUserKey` key type: consumer/media control.
pub const KEY_TYPE_MEDIA: u8 = 0x30;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum Ace68Error {
    #[error("layer must be {LAYER_SIZE} bytes, got {0}")]
    InvalidLayerLength(usize),
    #[error("key index {0} is out of range")]
    InvalidKeyIndex(usize),
    #[error("layer index {0} is out of range")]
    InvalidLayerIndex(u8),
    #[error("response is {0} bytes; expected 64")]
    InvalidReportLength(usize),
    #[error("invalid response magic or command echo")]
    InvalidResponse,
    #[error("response offset {actual:#06x}; expected {expected:#06x}")]
    UnexpectedOffset { expected: u16, actual: u16 },
    #[error("response payload exceeds its packet")]
    InvalidPayloadLength,
    #[error("HID error: {0}")]
    Hid(String),
    #[error("physical writes require MCHOSE_ALLOW_PHYSICAL=1")]
    PhysicalWriteDisabled,
    #[error("no ACE68 V2 configuration interface was found")]
    DeviceNotFound,
    #[error("device response timed out")]
    Timeout,
}

/// A single firmware key record: `[type, code1, code2]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyRecord {
    pub key_type: u8,
    pub code1: u8,
    pub code2: u8,
}

impl KeyRecord {
    /// Consumer-control (media) binding, e.g. Play/Pause = usage 0x00cd.
    pub const fn media(usage: u16) -> Self {
        Self {
            key_type: KEY_TYPE_MEDIA,
            code1: (usage & 0xff) as u8,
            code2: (usage >> 8) as u8,
        }
    }

    /// Plain keyboard key. `usage` is the HID keyboard usage (e.g. 0x22 = '5'),
    /// `modifiers` is the firmware modifier bitmask (code1).  Verified from the
    /// vendor's default layer dump: a plain key record is `[0x10, mods, usage]`.
    pub const fn basic(usage: u8, modifiers: u8) -> Self {
        Self {
            key_type: KEY_TYPE_BASIC,
            code1: modifiers,
            code2: usage,
        }
    }

    pub const fn to_bytes(self) -> [u8; 3] {
        [self.key_type, self.code1, self.code2]
    }
}

pub struct Ace68Codec;

impl Ace68Codec {
    /// Read `length` bytes at `offset` with `command` (chunked by the caller).
    pub fn encode_read(command: u8, offset: u16, length: u8) -> [u8; REPORT_SIZE] {
        encode_chunk(command, offset, length, &[])
    }

    /// All read chunks needed to fetch one keymap layer.
    pub fn keymap_read_requests(layer_index: u8) -> Result<Vec<[u8; REPORT_SIZE]>, Ace68Error> {
        let base = layer_base(layer_index)?;
        Ok((0..LAYER_SIZE)
            .step_by(CHUNK_SIZE)
            .map(|n| {
                let len = (LAYER_SIZE - n).min(CHUNK_SIZE) as u8;
                Self::encode_read(0x08, base + n as u16, len)
            })
            .collect())
    }

    /// Write chunks for one full keymap layer, mirroring the vendor's
    /// `_simpleFullSendCommand` with `chunkSize = 3` (record-aligned 54-byte
    /// chunks, last chunk re-anchored so it ends at the layer's final byte).
    pub fn keymap_write_requests(
        layer_index: u8,
        layer: &[u8],
    ) -> Result<Vec<[u8; REPORT_SIZE]>, Ace68Error> {
        if layer.len() != LAYER_SIZE {
            return Err(Ace68Error::InvalidLayerLength(layer.len()));
        }
        let base = layer_base(layer_index)?;
        let stride = (CHUNK_SIZE / KEY_RECORD_SIZE) * KEY_RECORD_SIZE; // 54
        let mut packets = Vec::new();
        let mut n = 0;
        while n < layer.len() {
            let end = (n + stride).min(layer.len());
            let (start, data) = if end - n < stride && n > 0 {
                let start = layer.len() - stride;
                (start, &layer[start..start + stride])
            } else {
                (n, &layer[n..end])
            };
            packets.push(encode_chunk(
                0x09,
                base + start as u16,
                data.len() as u8,
                data,
            ));
            n = end;
        }
        Ok(packets)
    }

    /// The single 56-byte write window that carries one key record.
    ///
    /// The vendor's UI does not rewrite the whole layer for a one-key remap: it
    /// sends one 56-byte (0x38) window anchored at the changed record. A live
    /// capture of the `5` key remap produced `offset = 2048 + 38*3 = 2162`
    /// with `len = 0x38`, which is exactly `key_index * 3` into the layer.
    pub fn keymap_write_window(
        layer_index: u8,
        layer: &[u8],
        key_index: usize,
    ) -> Result<[u8; REPORT_SIZE], Ace68Error> {
        if layer.len() != LAYER_SIZE {
            return Err(Ace68Error::InvalidLayerLength(layer.len()));
        }
        if key_index >= MAX_KEY_COUNT {
            return Err(Ace68Error::InvalidKeyIndex(key_index));
        }
        let base = layer_base(layer_index)?;
        let start = (key_index * KEY_RECORD_SIZE).min(LAYER_SIZE - CHUNK_SIZE);
        let end = (start + CHUNK_SIZE).min(LAYER_SIZE);
        Ok(encode_chunk(
            0x09,
            base + start as u16,
            (end - start) as u8,
            &layer[start..end],
        ))
    }

    /// Patch a single key record into a layer buffer.
    pub fn set_key(
        layer: &mut [u8],
        key_index: usize,
        record: KeyRecord,
    ) -> Result<(), Ace68Error> {
        if layer.len() != LAYER_SIZE {
            return Err(Ace68Error::InvalidLayerLength(layer.len()));
        }
        if key_index >= MAX_KEY_COUNT {
            return Err(Ace68Error::InvalidKeyIndex(key_index));
        }
        let at = key_index * KEY_RECORD_SIZE;
        layer[at..at + KEY_RECORD_SIZE].copy_from_slice(&record.to_bytes());
        Ok(())
    }

    /// Validate and extract a read response's payload window.
    pub fn decode_chunk(response: &[u8], command: u8, offset: u16) -> Result<Vec<u8>, Ace68Error> {
        if response.len() != REPORT_SIZE {
            return Err(Ace68Error::InvalidReportLength(response.len()));
        }
        if response[0] != 0xaa || response[1] != command {
            return Err(Ace68Error::InvalidResponse);
        }
        let actual_offset = u16::from_le_bytes([response[5], response[6]]);
        if actual_offset != offset {
            return Err(Ace68Error::UnexpectedOffset {
                expected: offset,
                actual: actual_offset,
            });
        }
        let window = response[4] as usize;
        if window > CHUNK_SIZE || 8 + window > REPORT_SIZE {
            return Err(Ace68Error::InvalidPayloadLength);
        }
        // byte 3 is the same additive checksum over bytes 4..64 as OUT.
        let expected = checksum(&response[4..]);
        if response[3] != expected {
            return Err(Ace68Error::InvalidResponse);
        }
        Ok(response[8..8 + window].to_vec())
    }
}

fn layer_base(layer_index: u8) -> Result<u16, Ace68Error> {
    // Firmware areas: layer*512, observed 0x0000..0x1700 for the UI's
    // profile/layer combinations. Bound to keep a bogus index off the wire.
    let base = (layer_index as u16)
        .checked_mul(LAYER_STRIDE)
        .ok_or(Ace68Error::InvalidLayerIndex(layer_index))?;
    if base > 0x1e00 {
        return Err(Ace68Error::InvalidLayerIndex(layer_index));
    }
    Ok(base)
}

fn encode_chunk(command: u8, offset: u16, length: u8, payload: &[u8]) -> [u8; REPORT_SIZE] {
    let mut packet = [0u8; REPORT_SIZE];
    packet[0] = 0x55;
    packet[1] = command;
    packet[4] = length;
    packet[5..7].copy_from_slice(&offset.to_le_bytes());
    let end = 8 + payload.len();
    packet[8..end].copy_from_slice(payload);
    packet[3] = checksum(&packet[4..]);
    packet
}

/// The vendor's checksum covers bytes 4..64 (length, offset and data), not the
/// payload alone. Verified against all 193 captured OUT packets and 227 IN
/// replies: the device answers a payload-only checksum with `0xab 'cserr'`.
fn checksum(body: &[u8]) -> u8 {
    body.iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}

/// Live HID client for the ACE68 V2-III config channel.
pub struct Ace68Hid {
    device: hidapi::HidDevice,
    allow_write: bool,
}

impl Ace68Hid {
    /// Open the board's MI_01 config interface. Writes stay gated behind
    /// `MCHOSE_ALLOW_PHYSICAL=1`; reads always work.
    pub fn open() -> Result<Self, Ace68Error> {
        let allow_write = std::env::var("MCHOSE_ALLOW_PHYSICAL").is_ok_and(|value| value == "1");
        Self::open_inner(allow_write)
    }

    /// Open the board with writes enabled. Intended for the desktop GUI, where
    /// the user's click on Apply is the consent, not an environment variable.
    pub fn open_for_app() -> Result<Self, Ace68Error> {
        Self::open_inner(true)
    }

    fn open_inner(allow_write: bool) -> Result<Self, Ace68Error> {
        let api = hidapi::HidApi::new().map_err(|e| Ace68Error::Hid(e.to_string()))?;
        let device = crate::device::enumerate_keyboards()
            .map_err(|e| Ace68Error::Hid(e.to_string()))?
            .into_iter()
            .next()
            .ok_or(Ace68Error::DeviceNotFound)?;
        let path = std::ffi::CString::new(device.path.as_str())
            .map_err(|e| Ace68Error::Hid(e.to_string()))?;
        let handle = api
            .open_path(path.as_c_str())
            .map_err(|e| Ace68Error::Hid(e.to_string()))?;
        Ok(Self {
            device: handle,
            allow_write,
        })
    }

    fn exchange(&self, packet: [u8; REPORT_SIZE]) -> Result<[u8; REPORT_SIZE], Ace68Error> {
        let command = packet[1];
        let offset = u16::from_le_bytes([packet[5], packet[6]]);
        // The config interface has no report IDs, but Windows hidapi still needs
        // the leading report-id byte: a 65-byte write reaches the board, a
        // 64-byte one is accepted and silently ignored (verified on hardware).
        let mut report = [0u8; REPORT_SIZE + 1];
        report[1..].copy_from_slice(&packet);
        let written = self
            .device
            .write(&report)
            .map_err(|e| Ace68Error::Hid(e.to_string()))?;
        if written == 0 {
            return Err(Ace68Error::Hid("zero-length HID write".into()));
        }
        for _ in 0..20 {
            let mut response = [0u8; REPORT_SIZE];
            let read = self
                .device
                .read_timeout(&mut response, 500)
                .map_err(|e| Ace68Error::Hid(e.to_string()))?;
            if read == 0 {
                continue;
            }
            if response[0] == 0xaa
                && response[1] == command
                && u16::from_le_bytes([response[5], response[6]]) == offset
            {
                return Ok(response);
            }
        }
        Err(Ace68Error::Timeout)
    }

    /// Read `len` bytes of any region with `command`, chunked by the wire's
    /// 56-byte window (mirrors the vendor channel's `_simpleGetCommand`).
    pub fn read_region(&self, command: u8, offset: u16, len: u16) -> Result<Vec<u8>, Ace68Error> {
        let mut out = Vec::with_capacity(len as usize);
        let mut done = 0u16;
        while done < len {
            let window = (len - done).min(CHUNK_SIZE as u16);
            let at = offset + done;
            let response = self.exchange(Ace68Codec::encode_read(command, at, window as u8))?;
            out.extend_from_slice(&Ace68Codec::decode_chunk(&response, command, at)?);
            done += window;
        }
        out.truncate(len as usize);
        Ok(out)
    }

    /// Send a write and consume its acknowledgement. Writes really do get an
    /// `0xAA` reply with the same command/offset; leaving it queued makes the
    /// next read or write see the previous command's acknowledgement, which is
    /// how a macro write could look committed while its body was still blank.
    fn send_checked(&self, packet: [u8; REPORT_SIZE]) -> Result<(), Ace68Error> {
        self.send_only(packet)?;
        let command = packet[1];
        let offset = u16::from_le_bytes([packet[5], packet[6]]);
        for _ in 0..20 {
            let mut response = [0u8; REPORT_SIZE];
            let read = self
                .device
                .read_timeout(&mut response, 500)
                .map_err(|e| Ace68Error::Hid(e.to_string()))?;
            if read == 0 {
                continue;
            }
            if response[0] == 0xaa
                && response[1] == command
                && u16::from_le_bytes([response[5], response[6]]) == offset
            {
                return Ok(());
            }
        }
        Err(Ace68Error::Timeout)
    }

    /// Write `payload` to any region with `command`, chunked at 56 bytes
    /// (mirrors the vendor channel's `_simpleSendCommand` / `_simpleFullSendCommand`).
    pub fn write_region(&self, command: u8, offset: u16, payload: &[u8]) -> Result<(), Ace68Error> {
        if !self.allow_write {
            return Err(Ace68Error::PhysicalWriteDisabled);
        }
        let mut done = 0usize;
        while done < payload.len() {
            let end = (done + CHUNK_SIZE).min(payload.len());
            let chunk = &payload[done..end];
            let mut packet = [0u8; REPORT_SIZE];
            packet[0] = 0x55;
            packet[1] = command;
            packet[4] = chunk.len() as u8;
            packet[5..7].copy_from_slice(&(offset + done as u16).to_le_bytes());
            packet[8..8 + chunk.len()].copy_from_slice(chunk);
            packet[3] = packet[4..].iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
            self.send_checked(packet)?;
            done = end;
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        Ok(())
    }

    pub fn build_info(&self) -> Result<String, Ace68Error> {
        // The vendor connect sequence sends 0xA9 (payload 01 01) before the
        // first 0x03 build-info query. Some firmware ignores queries until
        // this init packet is seen.
        let _ = self.exchange(Ace68Codec::encode_read(0xa9, 0, 2));
        let response = self.exchange(Ace68Codec::encode_read(0x03, 0, 56))?;
        let payload = Ace68Codec::decode_chunk(&response, 0x03, 0)?;
        let end = payload
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(payload.len());
        Ok(String::from_utf8_lossy(&payload[..end]).into_owned())
    }

    pub fn read_tgl(&self, profile: u8) -> Result<Vec<u8>, Ace68Error> {
        self.read_region(0xa6, profile as u16 * TGL_AREA as u16, TGL_AREA as u16)
    }

    pub fn write_tgl(&self, profile: u8, bytes: &[u8]) -> Result<(), Ace68Error> {
        self.write_region(0xa7, profile as u16 * TGL_AREA as u16, bytes)
    }

    pub fn read_mt(&self, profile: u8) -> Result<Vec<u8>, Ace68Error> {
        self.read_region(0xa4, profile as u16 * MT_AREA as u16, MT_AREA as u16)
    }

    pub fn write_mt(&self, profile: u8, bytes: &[u8]) -> Result<(), Ace68Error> {
        self.write_region(0xa5, profile as u16 * MT_AREA as u16, bytes)
    }

    pub fn read_dks(&self, profile: u8) -> Result<Vec<u8>, Ace68Error> {
        self.read_region(0xa2, profile as u16 * DKS_AREA as u16, DKS_AREA as u16)
    }

    /// Read the profile's 2048-byte macro area (16 slots, offset table at 0).
    /// The area is per-profile on this board (`macroMode.shared == false`).
    pub fn read_macros(&self, profile: u8) -> Result<Vec<u8>, Ace68Error> {
        self.read_region(
            0x0c,
            profile as u16 * crate::macros::MACRO_AREA_SIZE as u16,
            crate::macros::MACRO_AREA_SIZE as u16,
        )
    }

    /// Write the whole 2048-byte macro area and verify it by reading it back.
    /// Callers should build the buffer with `macros::pack_area` and only change
    /// the slots they intend to — this overwrites every macro in the profile.
    ///
    /// The firmware flushes macro writes to flash asynchronously: an immediate
    /// re-read can return the previous contents, and a long read straight after
    /// a write burst can time out. Poll until the area matches (or the window
    /// closes) instead of trusting one fixed delay.
    pub fn write_macros(&self, profile: u8, bytes: &[u8]) -> Result<(), Ace68Error> {
        self.write_region(
            0x0d,
            profile as u16 * crate::macros::MACRO_AREA_SIZE as u16,
            bytes,
        )?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        let mut last_error = None;
        while std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(400));
            match self.read_macros(profile) {
                Ok(back) if back == bytes => return Ok(()),
                Ok(back) => {
                    let first_diff = back
                        .iter()
                        .zip(bytes.iter())
                        .position(|(a, b)| a != b)
                        .unwrap_or(0);
                    last_error = Some(Ace68Error::Hid(format!(
                        "macro read-back mismatch at byte {first_diff}"
                    )));
                }
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or(Ace68Error::Timeout))
    }

    pub fn write_dks(&self, profile: u8, bytes: &[u8]) -> Result<(), Ace68Error> {
        self.write_region(0xa3, profile as u16 * DKS_AREA as u16, bytes)
    }

    pub fn read_layer(&self, layer_index: u8) -> Result<Vec<u8>, Ace68Error> {
        let requests = Ace68Codec::keymap_read_requests(layer_index)?;
        let mut layer = Vec::with_capacity(LAYER_SIZE);
        for request in requests {
            let offset = u16::from_le_bytes([request[5], request[6]]);
            let response = self.exchange(request)?;
            layer.extend_from_slice(&Ace68Codec::decode_chunk(&response, 0x08, offset)?);
        }
        layer.truncate(LAYER_SIZE);
        Ok(layer)
    }

    /// Write a full keymap layer. Gated behind `MCHOSE_ALLOW_PHYSICAL=1` at the
    /// transport, so a library caller cannot bypass the opt-in.
    pub fn write_layer(&self, layer_index: u8, layer: &[u8]) -> Result<(), Ace68Error> {
        if !self.allow_write {
            return Err(Ace68Error::PhysicalWriteDisabled);
        }
        for packet in Ace68Codec::keymap_write_requests(layer_index, layer)? {
            // Every write is acknowledged with a full 0xAA echo; leaving those
            // queued makes the next read consume a stale packet and report
            // blank or shifted data. Drain each ACK before sending the next.
            self.send_checked(packet)?;
        }
        Ok(())
    }

    /// Read every keymap area the firmware exposes (12 layers: 3 profiles x
    /// Win/Mac x base/Fn), or the first `limit` of them.
    pub fn read_layers(&self, limit: u8) -> Result<Vec<(u8, Vec<u8>)>, Ace68Error> {
        let mut out = Vec::new();
        for index in 0..limit {
            out.push((index, self.read_layer(index)?));
        }
        Ok(out)
    }

    /// Switch the active onboard profile.
    ///
    /// The firmware keeps the profile table in the "base" block (`0x04` read):
    /// `[activePos, length, order..]`, where `order[activePos]` is the profile
    /// index actually in use. Switching means writing that block back with a
    /// different `activePos` (command `0x0e`) — verified on hardware by
    /// `examples/probe_profile.rs`.
    pub fn switch_profile(&self, profile: u8) -> Result<(), Ace68Error> {
        if !self.allow_write {
            return Err(Ace68Error::PhysicalWriteDisabled);
        }
        let mut block = self.read_region(0x04, 0, 56)?;
        let length = block[1] as usize;
        let position = (0..length)
            .find(|pos| block.get(2 + pos).copied() == Some(profile))
            .ok_or(Ace68Error::InvalidLayerIndex(profile))?;
        block[0] = position as u8;
        self.write_region(0x0e, 0, &block)?;
        std::thread::sleep(std::time::Duration::from_millis(250));
        Ok(())
    }

    /// The profile index currently in use, from the base block.
    pub fn active_profile(&self) -> Result<u8, Ace68Error> {
        let block = self.read_region(0x04, 0, 56)?;
        let position = block[0] as usize;
        block
            .get(2 + position)
            .copied()
            .ok_or(Ace68Error::InvalidResponse)
    }

    /// Restore factory settings. `target` 255 = everything, otherwise the
    /// profile index (vendor `restoreFactorySettings`).
    pub fn restore_factory_settings(&self, target: u8) -> Result<(), Ace68Error> {
        if !self.allow_write {
            return Err(Ace68Error::PhysicalWriteDisabled);
        }
        self.write_region(0xee, 0, &[target])
    }

    /// Send a write packet without waiting for a reply. Firmware acknowledges
    /// config writes on its notification stream (or not at all), and the vendor
    /// UI chains them without per-packet acks.
    fn send_only(&self, packet: [u8; REPORT_SIZE]) -> Result<(), Ace68Error> {
        let mut report = [0u8; REPORT_SIZE + 1];
        report[1..].copy_from_slice(&packet);
        let written = self
            .device
            .write(&report)
            .map_err(|e| Ace68Error::Hid(e.to_string()))?;
        if written == 0 {
            return Err(Ace68Error::Hid("zero-length HID write".into()));
        }
        Ok(())
    }

    /// Read a layer, patch one key, write it back, and verify by re-reading.
    ///
    /// Uses the vendor's single-window write (one 56-byte chunk anchored at the
    /// changed record) rather than rewriting the whole layer.
    pub fn remap_key(
        &self,
        layer_index: u8,
        key_index: usize,
        record: KeyRecord,
    ) -> Result<(), Ace68Error> {
        let mut layer = self.read_layer(layer_index)?;
        Ace68Codec::set_key(&mut layer, key_index, record)?;
        if !self.allow_write {
            return Err(Ace68Error::PhysicalWriteDisabled);
        }
        let window = Ace68Codec::keymap_write_window(layer_index, &layer, key_index)?;
        let offset = u16::from_le_bytes([window[5], window[6]]);
        self.send_checked(window)?;
        // The firmware needs a moment to commit before the area reads back.
        std::thread::sleep(std::time::Duration::from_millis(300));
        let readback = self.read_layer(layer_index)?;
        let at = key_index * KEY_RECORD_SIZE;
        if readback[at..at + KEY_RECORD_SIZE] != record.to_bytes() {
            return Err(Ace68Error::Hid(format!(
                "read-back mismatch at offset {offset:#06x}: got {:02x?}",
                &readback[at..at + KEY_RECORD_SIZE]
            )));
        }
        Ok(())
    }
}
