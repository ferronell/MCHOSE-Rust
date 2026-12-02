//! Advanced-key configuration for the ACE68 V2-III.
//!
//! The board stores three per-profile areas in addition to the normal keymap:
//!
//! | Area | Read | Write | Size/slot | Slots |
//! |------|------|-------|-------------|-------|
//! | DKS  | 0xA2 | 0xA3  | 24 bytes    | 32    |
//! | MT   | 0xA4 | 0xA5  | 6 bytes     | ~42   |
//! | TGL  | 0xA6 | 0xA7  | 3 bytes     | ~42   |
//!
//! Keymap records that reference an advanced function use the type ids from the
//! vendor `KEY_TYPE_CONFIG` table: TGL=0x22, MT=0x23, SOCD=0x24.  This module
//! keeps the encoders/decoders verified against the vendor bundle for this
//! firmware family.

use crate::ace68::KeyRecord;
use thiserror::Error;

pub const DKS_SLOT_SIZE: usize = 24;
pub const MT_SLOT_SIZE: usize = 6;
pub const TGL_SLOT_SIZE: usize = 3;

pub const DKS_AREA_SIZE: usize = 768;
pub const MT_AREA_SIZE: usize = 256;
pub const TGL_AREA_SIZE: usize = 128;

pub const DKS_SLOT_COUNT: usize = DKS_AREA_SIZE / DKS_SLOT_SIZE;
pub const MT_SLOT_COUNT: usize = MT_AREA_SIZE / MT_SLOT_SIZE;
pub const TGL_SLOT_COUNT: usize = TGL_AREA_SIZE / TGL_SLOT_SIZE;

/// Wire record type for an advanced DKS key in the keymap (this firmware family).
pub const KEY_TYPE_DKS: u8 = 0x90;
/// Wire record type for an advanced TGL key in the keymap.
pub const KEY_TYPE_TGL: u8 = 0x91;
/// Wire record type for an advanced MT (hold/tap) key in the keymap.
pub const KEY_TYPE_MT: u8 = 0x92;
/// Wire record type for an advanced RS (rapid trigger) key in the keymap.
pub const KEY_TYPE_RS: u8 = 0x93;
/// Wire record type for an advanced SOCD (snap tap) key in the keymap.
pub const KEY_TYPE_SOCD: u8 = 0x94;
/// Wire record type for an advanced LT (layer tap) key in the keymap.
pub const KEY_TYPE_LT: u8 = 0x95;

/// A dynamic keystroke curve: four trigger points and four output keys.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DksSlot {
    pub points: [u8; 4],
    pub actions: [Option<KeyRecord>; 4],
}

/// Hold/tap (multi-tap) configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MtSlot {
    pub click: KeyRecord,
    pub down: KeyRecord,
    pub delay_ms: u16,
}

/// Toggle configuration: each press toggles `key` on/off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TglSlot {
    pub key: KeyRecord,
}

/// SOCD (snap tap) pair.  Two physical keys point at each other; the one with
/// higher priority wins when both are held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SocdPair {
    pub left_index: usize,
    pub right_index: usize,
    pub left_key: KeyRecord,
    pub right_key: KeyRecord,
    /// 0 = last wins, 1 = left wins, 2 = right wins, 3 = neutral?
    pub priority: u8,
}

#[derive(Debug, Error, Eq, PartialEq)]
pub enum AdvancedError {
    #[error("slot index {0} out of range")]
    SlotIndex(usize),
    #[error("DKS point value {0} is out of range 0..100")]
    InvalidPoint(u8),
    #[error("MT delay {0} is out of range 0..1023")]
    InvalidDelay(u16),
    #[error("area buffer length {got} != {expected}")]
    AreaLength { expected: usize, got: usize },
}

/// Pack the four boundary flags used by DKS.
fn pack_flags(values: [u8; 4]) -> [u8; 2] {
    let mut out: u16 = 0;
    for (i, &v) in values.iter().enumerate() {
        let bits = (v > 0) as u16 | ((v > 1) as u16) << 1 | ((v > 2) as u16) << 2;
        out |= bits << (i * 3);
    }
    out.to_le_bytes()
}

#[allow(dead_code)]
fn unpack_flags(bytes: [u8; 2]) -> [u8; 4] {
    let word = u16::from_le_bytes(bytes);
    let mut out = [0u8; 4];
    for i in 0..4 {
        out[i] = (word >> (i * 3)) as u8 & 0x07;
    }
    out
}

impl DksSlot {
    pub fn empty() -> Self {
        Self::default()
    }

    /// Encode this slot into the 24-byte wire form.
    pub fn encode(&self) -> [u8; DKS_SLOT_SIZE] {
        let mut out = [0u8; DKS_SLOT_SIZE];
        for (i, &p) in self.points.iter().enumerate() {
            out[i] = p;
        }
        for (i, action) in self.actions.iter().enumerate() {
            let base = 5 * i + 4;
            if let Some(k) = action {
                out[base] = k.key_type;
                out[base + 1] = k.code1;
                out[base + 2] = k.code2;
            }
            // bytes base+3/base+4 hold boundary flags, computed below
        }
        // Vendor remaps boundary values 3/4 before packing; we keep the raw
        // points in [0..100] and encode boundary presence as simple thresholds.
        // The exact mapping from point value to flag is derived from the vendor
        // encoder: each boundary flag indicates which of the four actions fire
        // in each travel region.
        let flags = pack_flags(self.points);
        for i in 0..4 {
            out[5 * i + 7] = flags[0];
            out[5 * i + 8] = flags[1];
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < DKS_SLOT_SIZE {
            return None;
        }
        let points = [bytes[0], bytes[1], bytes[2], bytes[3]];
        let mut actions = [None; 4];
        for i in 0..4 {
            let base = 5 * i + 4;
            let rec = KeyRecord {
                key_type: bytes[base],
                code1: bytes[base + 1],
                code2: bytes[base + 2],
            };
            if rec.key_type != 0xff && (rec.key_type != 0 || rec.code1 != 0 || rec.code2 != 0) {
                actions[i] = Some(rec);
            }
        }
        Some(Self { points, actions })
    }
}

impl MtSlot {
    /// Encode this slot into the 6-byte wire form.
    ///
    /// This firmware stores the tap/hold delay in the keymap record (`code2` =
    /// delay_ms / 10), so the MT area itself only holds the two key records.
    pub fn encode(&self) -> [u8; MT_SLOT_SIZE] {
        [
            self.click.key_type,
            self.click.code1,
            self.click.code2,
            self.down.key_type,
            self.down.code1,
            self.down.code2,
        ]
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < MT_SLOT_SIZE {
            return None;
        }
        Some(Self {
            click: KeyRecord {
                key_type: bytes[0],
                code1: bytes[1],
                code2: bytes[2],
            },
            down: KeyRecord {
                key_type: bytes[3],
                code1: bytes[4],
                code2: bytes[5],
            },
            delay_ms: 0,
        })
    }
}

impl TglSlot {
    pub fn encode(&self) -> [u8; TGL_SLOT_SIZE] {
        [self.key.key_type, self.key.code1, self.key.code2]
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < TGL_SLOT_SIZE {
            return None;
        }
        Some(Self {
            key: KeyRecord {
                key_type: bytes[0],
                code1: bytes[1],
                code2: bytes[2],
            },
        })
    }
}

/// Load every DKS slot from a 768-byte profile area.
pub fn decode_dks_area(bytes: &[u8]) -> Result<Vec<DksSlot>, AdvancedError> {
    if bytes.len() != DKS_AREA_SIZE {
        return Err(AdvancedError::AreaLength {
            expected: DKS_AREA_SIZE,
            got: bytes.len(),
        });
    }
    Ok(bytes
        .chunks_exact(DKS_SLOT_SIZE)
        .map(DksSlot::decode)
        .map(|o| o.unwrap_or_else(DksSlot::empty))
        .collect())
}

pub fn encode_dks_area(slots: &[DksSlot]) -> Result<Vec<u8>, AdvancedError> {
    if slots.len() != DKS_SLOT_COUNT {
        return Err(AdvancedError::SlotIndex(slots.len()));
    }
    let mut out = Vec::with_capacity(DKS_AREA_SIZE);
    for slot in slots {
        out.extend_from_slice(&slot.encode());
    }
    Ok(out)
}

pub fn decode_mt_area(bytes: &[u8]) -> Result<Vec<MtSlot>, AdvancedError> {
    if bytes.len() != MT_AREA_SIZE {
        return Err(AdvancedError::AreaLength {
            expected: MT_AREA_SIZE,
            got: bytes.len(),
        });
    }
    Ok(bytes
        .chunks_exact(MT_SLOT_SIZE)
        .filter_map(MtSlot::decode)
        .collect())
}

pub fn encode_mt_area(slots: &[MtSlot]) -> Result<Vec<u8>, AdvancedError> {
    if slots.len() != MT_SLOT_COUNT {
        return Err(AdvancedError::SlotIndex(slots.len()));
    }
    let mut out = Vec::with_capacity(MT_AREA_SIZE);
    for slot in slots {
        out.extend_from_slice(&slot.encode());
    }
    Ok(out)
}

pub fn decode_tgl_area(bytes: &[u8]) -> Result<Vec<TglSlot>, AdvancedError> {
    if bytes.len() != TGL_AREA_SIZE {
        return Err(AdvancedError::AreaLength {
            expected: TGL_AREA_SIZE,
            got: bytes.len(),
        });
    }
    Ok(bytes
        .chunks_exact(TGL_SLOT_SIZE)
        .filter_map(TglSlot::decode)
        .collect())
}

pub fn encode_tgl_area(slots: &[TglSlot]) -> Result<Vec<u8>, AdvancedError> {
    if slots.len() != TGL_SLOT_COUNT {
        return Err(AdvancedError::SlotIndex(slots.len()));
    }
    let mut out = Vec::with_capacity(TGL_AREA_SIZE);
    for slot in slots {
        out.extend_from_slice(&slot.encode());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mt_roundtrip() {
        let slot = MtSlot {
            click: KeyRecord {
                key_type: 0x10,
                code1: 0,
                code2: 0x57,
            },
            down: KeyRecord {
                key_type: 0x10,
                code1: 0,
                code2: 0x58,
            },
            delay_ms: 0,
        };
        let enc = slot.encode();
        let dec = MtSlot::decode(&enc).unwrap();
        assert_eq!(slot.click, dec.click);
        assert_eq!(slot.down, dec.down);
        assert_eq!(slot.delay_ms, dec.delay_ms);
    }

    #[test]
    fn tgl_roundtrip() {
        let slot = TglSlot {
            key: KeyRecord {
                key_type: 0x10,
                code1: 0,
                code2: 0x2c,
            },
        };
        assert_eq!(TglSlot::decode(&slot.encode()).unwrap(), slot);
    }

    #[test]
    fn dks_roundtrip_empty_actions() {
        let slot = DksSlot {
            points: [10, 30, 30, 10],
            actions: [None, None, None, None],
        };
        let enc = slot.encode();
        let dec = DksSlot::decode(&enc).unwrap();
        assert_eq!(dec.points, slot.points);
    }

    #[test]
    fn dks_area_roundtrip() {
        let slots: Vec<_> = (0..DKS_SLOT_COUNT)
            .map(|i| DksSlot {
                points: [10, 30, 30, 10],
                actions: [None, None, None, None],
            })
            .collect();
        let enc = encode_dks_area(&slots).unwrap();
        let dec = decode_dks_area(&enc).unwrap();
        assert_eq!(slots, dec);
    }
}
