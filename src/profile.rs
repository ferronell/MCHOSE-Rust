//! Versioned user profiles: named sets of key remaps that can be serialized
//! to JSON, validated against a model's firmware positions, and later applied
//! to a device through the keymap codec.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

use crate::models::ace68_v2;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum ProfileError {
    #[error("profile schema version {0} is not supported (expected {SCHEMA_VERSION})")]
    UnsupportedSchema(u32),
    #[error("firmware position {0} does not exist on this model")]
    UnknownPosition(u8),
    #[error("modifier mask {0:#010b} uses bits outside Ctrl/Shift/Alt/Win")]
    InvalidModifiers(u8),
    #[error("profile JSON is invalid: {0}")]
    Json(String),
}

/// A single remapped key: a HID usage plus optional modifier bits
/// (bit 0 = Ctrl, 1 = Shift, 2 = Alt, 3 = Win).
///
/// `consumer` distinguishes the Consumer page from the Keyboard page: some
/// numeric usages exist in both (0x00E2 is Keyboard `LAlt` and Consumer `Mute`),
/// so the page cannot be inferred from the number alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct KeyBinding {
    pub usage: u16,
    pub modifiers: u8,
    #[serde(default)]
    pub consumer: bool,
}

impl KeyBinding {
    pub const fn from_usage(usage: u16) -> Self {
        Self {
            usage,
            modifiers: 0,
            consumer: false,
        }
    }

    /// A Consumer-page usage (media keys). Distinct from `from_usage` even when
    /// the numeric value overlaps a Keyboard-page usage.
    pub const fn media(usage: u16) -> Self {
        Self {
            usage,
            modifiers: 0,
            consumer: true,
        }
    }

    pub const fn with_modifiers(usage: u16, modifiers: u8) -> Self {
        Self {
            usage,
            modifiers,
            consumer: false,
        }
    }

    /// Convert to the 4-byte keycode value the firmware expects:
    /// byte 0 = modifier mask, bytes 1-2 = little-endian HID usage, byte 3 = 0.
    pub fn to_value(self) -> u32 {
        (self.modifiers as u32) | ((self.usage as u32) << 8)
    }

    pub fn from_value(value: u32) -> Self {
        Self {
            usage: ((value >> 8) & 0xffff) as u16,
            modifiers: (value & 0xff) as u8,
            consumer: false,
        }
    }

    fn validate(self) -> Result<(), ProfileError> {
        if self.modifiers & !0b1111 != 0 {
            return Err(ProfileError::InvalidModifiers(self.modifiers));
        }
        Ok(())
    }

    /// Convert this binding into an ACE68 firmware key record.
    ///
    /// - Consumer-page bindings become a media record `[0x30, lo, hi]`.
    /// - USB HID modifier usages (0xe0..=0xe7) become `[0x10, bitmask, 0x00]`.
    /// - Everything else becomes a plain key record `[0x10, modifiers, usage]`.
    ///
    /// Returns `None` for usages this firmware cannot express (the custom mouse
    /// keycodes 300..=304 that the emulator used).
    pub fn to_ace68_record(self) -> Option<crate::ace68::KeyRecord> {
        if self.consumer {
            return Some(crate::ace68::KeyRecord::media(self.usage));
        }
        match self.usage {
            0xe0..=0xe7 => {
                let mask = 1u8 << (self.usage - 0xe0);
                Some(crate::ace68::KeyRecord::basic(0, mask))
            }
            0x012c..=0x0130 => None,
            usage if usage > 0xff => Some(crate::ace68::KeyRecord::media(usage)),
            usage => Some(crate::ace68::KeyRecord::basic(usage as u8, self.modifiers)),
        }
    }

    /// Best-effort reverse of [`to_ace68_record`] for a record read from the
    /// device.  Returns `None` for records this UI cannot represent.
    pub fn from_ace68_record(record: crate::ace68::KeyRecord) -> Option<Self> {
        match record.key_type {
            crate::ace68::KEY_TYPE_BASIC => {
                if record.code2 == 0 && record.code1 != 0 && record.code1.count_ones() == 1 {
                    // Modifier record: `[0x10, bitmask, 0x00]`.
                    let bit = record.code1.trailing_zeros() as u16;
                    Some(Self::from_usage(0xe0 + bit))
                } else {
                    Some(Self::with_modifiers(record.code2 as u16, record.code1))
                }
            }
            crate::ace68::KEY_TYPE_MEDIA => {
                let usage = u16::from_le_bytes([record.code1, record.code2]);
                Some(Self::media(usage))
            }
            _ => None,
        }
    }
}

/// Ctrl/Shift/Alt/Win prefix for a keyboard modifier mask, e.g. `"Ctrl+Shift+"`.
pub fn modifier_prefix(mask: u8) -> String {
    let mut out = String::new();
    for (bit, name) in [
        (0b0001, "Ctrl"),
        (0b0010, "Shift"),
        (0b0100, "Alt"),
        (0b1000, "Win"),
    ] {
        if mask & bit != 0 {
            out.push_str(name);
            out.push('+');
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfileData {
    name: String,
    #[serde(default, with = "position_map")]
    keys: BTreeMap<u8, KeyBinding>,
}

/// Serde helper: JSON object keys are strings, so stringify the u8 positions on
/// the way out and parse them back on the way in.
mod position_map {
    use super::{BTreeMap, KeyBinding};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S>(map: &BTreeMap<u8, KeyBinding>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let stringified: BTreeMap<String, KeyBinding> = map
            .iter()
            .map(|(position, binding)| (position.to_string(), *binding))
            .collect();
        stringified.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<BTreeMap<u8, KeyBinding>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let stringified = BTreeMap::<String, KeyBinding>::deserialize(deserializer)?;
        let mut map = BTreeMap::new();
        for (key, binding) in stringified {
            let position = key.parse::<u8>().map_err(serde::de::Error::custom)?;
            map.insert(position, binding);
        }
        Ok(map)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    schema_version: u32,
    #[serde(flatten)]
    data: ProfileData,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            data: ProfileData {
                name: name.into(),
                keys: BTreeMap::new(),
            },
        }
    }

    pub fn name(&self) -> &str {
        &self.data.name
    }

    pub fn rename(&mut self, name: impl Into<String>) {
        self.data.name = name.into();
    }

    pub fn set_key(&mut self, position: u8, binding: KeyBinding) {
        self.data.keys.insert(position, binding);
    }

    pub fn clear_key(&mut self, position: u8) {
        self.data.keys.remove(&position);
    }

    pub fn key(&self, position: u8) -> Option<&KeyBinding> {
        self.data.keys.get(&position)
    }

    pub fn keys(&self) -> impl Iterator<Item = (u8, &KeyBinding)> {
        self.data
            .keys
            .iter()
            .map(|(position, binding)| (*position, binding))
    }

    pub fn is_empty(&self) -> bool {
        self.data.keys.is_empty()
    }

    /// Validate every binding against the ACE68 V2 firmware positions.
    pub fn validate(&self) -> Result<(), ProfileError> {
        for (position, binding) in &self.data.keys {
            if ace68_v2::by_position(*position).is_none() {
                return Err(ProfileError::UnknownPosition(*position));
            }
            binding.validate()?;
        }
        Ok(())
    }

    /// Encode the whole profile as `(position, value)` records for the keymap
    /// codec, sorted by position.
    pub fn to_records(&self) -> Vec<(u16, u32)> {
        self.data
            .keys
            .iter()
            .map(|(position, binding)| (*position as u16, binding.to_value()))
            .collect()
    }

    pub fn to_json(&self) -> Result<String, ProfileError> {
        serde_json::to_string_pretty(self).map_err(|error| ProfileError::Json(error.to_string()))
    }

    pub fn from_json(json: &str) -> Result<Self, ProfileError> {
        let profile: Profile =
            serde_json::from_str(json).map_err(|error| ProfileError::Json(error.to_string()))?;
        if profile.schema_version != SCHEMA_VERSION {
            return Err(ProfileError::UnsupportedSchema(profile.schema_version));
        }
        Ok(profile)
    }
}
