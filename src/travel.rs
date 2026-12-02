//! Per-key switch configuration (`0xa0` read / `0xa1` write).
//!
//! 1024 bytes per profile = 128 keys x 8 bytes. Layout recovered from the
//! vendor encoders `eg` (write) and `ep` (parse) in chunk `1266-*.js`, and
//! confirmed on hardware: a write to `0xa1` at offset 0 whose only change was
//! byte 2 (actuation) read back with exactly that byte changed
//! (examples/config_write.rs).
//!
//! ```text
//! [0]   low nibble = switch type, bits 4-7 = 0xa0 tag (firmware-side)
//! [1]   low nibble = key mode, high nibble = priority
//! [2]   key actuation - 1, low byte
//! [3]   bit0 = actuation high bit, bits 1-2 release precision,
//!       bits 3-4 press precision
//! [4]   rapid-trigger press - 1, low byte
//! [5]   bit0 = rt press high bit, bits 1-7 press dead zone
//! [6]   rapid-trigger release - 1, low byte
//! [7]   bit0 = rt release high bit, bits 1-7 release dead zone
//! ```

use serde::{Deserialize, Serialize};

/// Keys the per-key config area covers.
pub const RT_KEY_COUNT: usize = 128;
/// Bytes per key in the per-key config area.
pub const RT_RECORD_SIZE: usize = 8;
/// Total area size per profile.
pub const RT_AREA_SIZE: usize = RT_KEY_COUNT * RT_RECORD_SIZE;

/// Per-key switch settings as the UI shows them.
///
/// Actuation and rapid-trigger distances are stored as `value - 1` on the wire,
/// so the smallest representable distance is 1 (0.01 mm on a 0.01 mm grid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeySwitch {
    pub switch_type: u8,
    pub key_mode: u8,
    pub priority: u8,
    /// Actuation point, in the firmware's distance units.
    pub actuation: u16,
    pub press_precision: u8,
    pub release_precision: u8,
    pub rt_press: u16,
    pub rt_release: u16,
    pub press_deadzone: u8,
    pub release_deadzone: u8,
}

impl Default for KeySwitch {
    fn default() -> Self {
        Self {
            switch_type: 0,
            key_mode: 1,
            priority: 0,
            actuation: 150,
            press_precision: 0,
            release_precision: 0,
            rt_press: 44,
            rt_release: 32,
            press_deadzone: 0,
            release_deadzone: 0,
        }
    }
}

impl KeySwitch {
    /// Decode one 8-byte record.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < RT_RECORD_SIZE {
            return None;
        }
        let actuation = u16::from_le_bytes([bytes[2], bytes[3] & 0x01]) + 1;
        let rt_press = u16::from_le_bytes([bytes[4], bytes[5] & 0x01]) + 1;
        let rt_release = u16::from_le_bytes([bytes[6], bytes[7] & 0x01]) + 1;
        Some(Self {
            switch_type: bytes[0] & 0x0f,
            key_mode: bytes[1] & 0x0f,
            priority: bytes[1] >> 4,
            actuation,
            press_precision: (bytes[3] >> 3) & 0x03,
            release_precision: (bytes[3] >> 1) & 0x03,
            rt_press,
            rt_release,
            press_deadzone: (bytes[5] >> 1) & 0x7f,
            release_deadzone: (bytes[7] >> 1) & 0x7f,
        })
    }

    /// Encode into an 8-byte record, preserving the vendor tag in byte 0's high
    /// nibble.
    pub fn encode(&self, out: &mut [u8]) -> bool {
        if out.len() < RT_RECORD_SIZE {
            return false;
        }
        let actuation = self.actuation.saturating_sub(1);
        let rt_press = self.rt_press.saturating_sub(1);
        let rt_release = self.rt_release.saturating_sub(1);
        out[0] = (out[0] & 0xf0) | (self.switch_type & 0x0f);
        out[1] = ((self.priority & 0x0f) << 4) | (self.key_mode & 0x0f);
        out[2] = (actuation & 0xff) as u8;
        out[3] = (actuation >> 8) as u8 & 0x01
            | ((self.press_precision & 0x03) << 3)
            | ((self.release_precision & 0x03) << 1);
        out[4] = (rt_press & 0xff) as u8;
        out[5] = ((rt_press >> 8) as u8 & 0x01) | ((self.press_deadzone & 0x7f) << 1);
        out[6] = (rt_release & 0xff) as u8;
        out[7] = ((rt_release >> 8) as u8 & 0x01) | ((self.release_deadzone & 0x7f) << 1);
        true
    }
}

/// One profile's per-key switch settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TravelMap {
    pub profile: u8,
    bytes: Vec<u8>,
    original: Vec<u8>,
}

impl TravelMap {
    pub fn from_bytes(profile: u8, bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() != RT_AREA_SIZE {
            return None;
        }
        Some(Self {
            profile,
            original: bytes.clone(),
            bytes,
        })
    }

    pub fn get(&self, index: usize) -> Option<KeySwitch> {
        if index >= RT_KEY_COUNT {
            return None;
        }
        let at = index * RT_RECORD_SIZE;
        KeySwitch::parse(&self.bytes[at..at + RT_RECORD_SIZE])
    }

    pub fn set(&mut self, index: usize, config: KeySwitch) -> bool {
        if index >= RT_KEY_COUNT {
            return false;
        }
        let at = index * RT_RECORD_SIZE;
        let before = self.bytes[at..at + RT_RECORD_SIZE].to_vec();
        if !config.encode(&mut self.bytes[at..at + RT_RECORD_SIZE]) {
            return false;
        }
        self.bytes[at..at + RT_RECORD_SIZE] != before
    }

    /// Set the actuation point for every key at once (the vendor's
    /// `setAllKeyTravel`), returning how many keys changed.
    pub fn set_all_actuation(&mut self, actuation: u16) -> usize {
        (0..RT_KEY_COUNT)
            .filter(|index| {
                let mut config = self.get(*index).unwrap_or_default();
                if config.actuation == actuation {
                    return false;
                }
                config.actuation = actuation;
                self.set(*index, config)
            })
            .count()
    }

    pub fn is_dirty(&self) -> bool {
        self.bytes != self.original
    }

    /// Byte ranges that differ, so a write can send only those windows.
    pub fn changed_ranges(&self, chunk: usize) -> Vec<(u16, usize)> {
        let mut ranges = Vec::new();
        let mut start: Option<usize> = None;
        for at in (0..RT_AREA_SIZE).step_by(chunk) {
            let end = (at + chunk).min(RT_AREA_SIZE);
            let differs = self.bytes[at..end] != self.original[at..end];
            match (differs, start) {
                (true, None) => start = Some(at),
                (false, Some(from)) => {
                    ranges.push((from as u16, at - from));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(from) = start {
            ranges.push((from as u16, RT_AREA_SIZE - from));
        }
        ranges
    }

    pub fn mark_clean(&mut self) {
        self.original = self.bytes.clone();
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        // A live read from profile 0 repeats this record for every key.
        let record = [0xa0u8, 0x01, 0x95, 0x14, 0x2b, 0x1f, 0x2b, 0x1f];
        let mut bytes = vec![0u8; RT_AREA_SIZE];
        for chunk in bytes.chunks_exact_mut(RT_RECORD_SIZE) {
            chunk.copy_from_slice(&record);
        }
        bytes
    }

    #[test]
    fn parses_a_live_record() {
        let config = KeySwitch::parse(&[0xa0, 0x01, 0x95, 0x14, 0x2b, 0x1f, 0x2b, 0x1f]).unwrap();
        assert_eq!(config.switch_type, 0);
        assert_eq!(config.key_mode, 1);
        assert_eq!(config.priority, 0);
        // 0x95 + 0x00<<8 + 1 = 150 actuation units on this board's default.
        assert_eq!(config.actuation, 150);
        // 0x2b + 0x01<<8 + 1 = 300, exactly what the vendor parser yields.
        assert_eq!(config.rt_press, 300);
        assert_eq!(config.rt_release, 300);
        assert_eq!(config.press_deadzone, 15);
        assert_eq!(config.release_deadzone, 15);
    }

    #[test]
    fn a_no_op_encode_reproduces_the_record() {
        let record = [0xa0u8, 0x01, 0x95, 0x14, 0x2b, 0x1f, 0x2b, 0x1f];
        let config = KeySwitch::parse(&record).unwrap();
        let mut out = record;
        assert!(config.encode(&mut out));
        assert_eq!(out, record);
    }

    #[test]
    fn changing_actuation_touches_only_the_expected_bytes() {
        let map_bytes = sample();
        let mut map = TravelMap::from_bytes(0, map_bytes).unwrap();
        assert!(!map.is_dirty());

        let mut config = map.get(0).unwrap();
        config.actuation = 100;
        assert!(map.set(0, config));
        assert!(map.is_dirty());
        assert_eq!(map.get(0).unwrap().actuation, 100);
        // The rest of the area is untouched.
        assert_eq!(map.changed_ranges(56), vec![(0, 56)]);
    }

    #[test]
    fn set_all_actuation_reports_every_changed_key() {
        let mut map = TravelMap::from_bytes(0, sample()).unwrap();
        assert_eq!(map.set_all_actuation(120), RT_KEY_COUNT);
        assert_eq!(map.set_all_actuation(120), 0);
        assert_eq!(map.get(7).unwrap().actuation, 120);
    }

    #[test]
    fn a_wrong_length_area_is_rejected() {
        assert!(TravelMap::from_bytes(0, vec![0u8; 10]).is_none());
    }
}
