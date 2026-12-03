//! Layer / profile model for the ACE68 V2-III.
//!
//! The board stores 12 keymap areas of 512 bytes (`0x0800`-stepped 512-byte
//! areas, read with command `0x08`): 3 onboard profiles x 4 keyboard layers.
//! Layer order inside a profile is Win base, Win Fn, Mac base, Mac Fn — proven
//! from a live read of this firmware (base layers carry the letters, Fn layers
//! carry the media/lighting functions, and index 84's `f0 ff 0N` record
//! encodes the profile index N).
//!
//! Each record is 3 bytes: `[type, code1, code2]`.

use crate::ace68::{KEY_RECORD_SIZE, LAYER_SIZE, MAX_KEY_COUNT};

/// Onboard profiles the firmware exposes (`0x0800` areas 0..=11, 4 layers each).
pub const PROFILE_COUNT: u8 = 3;
/// Keyboard layers per profile: Win base, Win Fn, Mac base, Mac Fn.
pub const LAYERS_PER_PROFILE: u8 = 4;

/// Which operating-system layer set a layer belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Os {
    Windows,
    Mac,
}

impl Os {
    pub const fn label(self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::Mac => "macOS",
        }
    }

    pub const fn layers(self) -> [LayerKind; 2] {
        match self {
            Os::Windows => [LayerKind::Base, LayerKind::Fn],
            Os::Mac => [LayerKind::Base, LayerKind::Fn],
        }
    }
}

/// Base layer or the Fn layer above it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayerKind {
    Base,
    Fn,
}

impl LayerKind {
    pub const fn label(self) -> &'static str {
        match self {
            LayerKind::Base => "Base",
            LayerKind::Fn => "Fn",
        }
    }
}

/// Identifies one of the twelve keymap areas.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct LayerId {
    pub profile: u8,
    pub os: u8,   // 0 = Windows, 1 = Mac
    pub kind: u8, // 0 = base, 1 = Fn
}

impl LayerId {
    pub const fn new(profile: u8, os: u8, kind: u8) -> Self {
        Self { profile, os, kind }
    }

    /// Index the firmware uses: `profile * 4 + os * 2 + kind`.
    pub const fn index(self) -> u8 {
        self.profile * LAYERS_PER_PROFILE + self.os * 2 + self.kind
    }

    /// The custom (free) layer group: layers 12–15, which no profile uses.
    ///
    /// The firmware's keymap area is 16 areas of 512 bytes
    /// (`0x08032000 + key*3 + layer*0x200`), and profiles only consume
    /// `profile*4 + sub` for three profiles — 0–11. `FUN_08005718` stores the
    /// Fn record's `LL` byte straight into the layer register with no clamp, so
    /// pointing a key's hold at layer 12–15 gives a second, fully independent
    /// Fn-style layer with no firmware patch and no software hook.
    pub const fn is_custom(self) -> bool {
        self.profile == CUSTOM_PROFILE
    }

    /// 0–3 for a custom layer, `None` otherwise.
    pub const fn custom_slot(self) -> Option<u8> {
        if self.is_custom() {
            Some(self.os * 2 + self.kind)
        } else {
            None
        }
    }

    pub const fn os_label(self) -> &'static str {
        if self.is_custom() {
            return CUSTOM_LAYER_NAMES[(self.os * 2 + self.kind) as usize];
        }
        if self.os == 0 { "Windows" } else { "macOS" }
    }

    pub const fn kind_label(self) -> &'static str {
        if self.is_custom() {
            "custom"
        } else if self.kind == 0 {
            "Base"
        } else {
            "Fn"
        }
    }

    /// "Custom B"-style label for a custom layer, `None` for a normal one.
    pub fn custom_label(self) -> Option<&'static str> {
        self.custom_slot().map(|slot| CUSTOM_LAYER_NAMES[slot as usize])
    }
}

/// Display names for keymap layers 12–15, the areas no profile addresses.
pub const CUSTOM_LAYER_NAMES: [&str; 4] = ["Custom A", "Custom B", "Custom C", "Custom D"];

/// Pseudo-profile index the free layers are filed under. `index()` is
/// `profile * LAYERS_PER_PROFILE + os * 2 + kind`, so profile 3 puts the four
/// custom layers exactly at 12–15.
pub const CUSTOM_PROFILE: u8 = PROFILE_COUNT;

/// Every custom (free) layer id, index 12–15.
pub const CUSTOM_LAYERS: [LayerId; 4] = [
    LayerId::new(CUSTOM_PROFILE, 0, 0),
    LayerId::new(CUSTOM_PROFILE, 0, 1),
    LayerId::new(CUSTOM_PROFILE, 1, 0),
    LayerId::new(CUSTOM_PROFILE, 1, 1),
];

/// The free keymap layer nearest to a custom slot: `Custom A`→12 … `Custom D`→15.
pub const fn custom_layer_index(slot: u8) -> u8 {
    (CUSTOM_PROFILE * LAYERS_PER_PROFILE) + slot
}

impl Default for LayerId {
    /// The vendor's "Win Default" layer, which earlier releases edited.
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

/// One 512-byte keymap area with its 128 key records.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layer {
    pub id: LayerId,
    bytes: Vec<u8>,
    /// Records as last read from (or applied to) the device.
    original: Vec<[u8; 3]>,
}

impl Layer {
    /// Wrap raw layer bytes from the device.
    pub fn from_bytes(id: LayerId, bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() != LAYER_SIZE {
            return None;
        }
        let original = records_of(&bytes);
        Some(Self {
            id,
            bytes,
            original,
        })
    }

    pub fn records(&self) -> Vec<[u8; 3]> {
        records_of(&self.bytes)
    }

    pub fn record(&self, index: usize) -> Option<[u8; 3]> {
        if index >= MAX_KEY_COUNT {
            return None;
        }
        let at = index * KEY_RECORD_SIZE;
        Some([self.bytes[at], self.bytes[at + 1], self.bytes[at + 2]])
    }

    pub fn set_record(&mut self, index: usize, record: [u8; 3]) -> bool {
        if index >= MAX_KEY_COUNT {
            return false;
        }
        let at = index * KEY_RECORD_SIZE;
        if self.bytes[at..at + KEY_RECORD_SIZE] == record {
            return false;
        }
        self.bytes[at..at + KEY_RECORD_SIZE].copy_from_slice(&record);
        true
    }

    pub fn is_dirty(&self) -> bool {
        self.records() != self.original
    }

    /// Indices whose record differs from what the device holds.
    pub fn changed_indices(&self) -> Vec<usize> {
        let current = self.records();
        (0..current.len())
            .filter(|i| current[*i] != self.original[*i])
            .collect()
    }

    pub fn mark_clean(&mut self) {
        self.original = self.records();
    }

    /// Replace the whole 384-byte map (staging a seed). The previous device
    /// contents stay in `original`, so the change shows up as dirty and Apply
    /// writes it like any other edit.
    pub fn replace(&mut self, bytes: Vec<u8>) -> bool {
        if bytes.len() != LAYER_SIZE {
            return false;
        }
        self.bytes = bytes;
        true
    }

    /// Indices whose record differs from the base layer passed in. Used by the
    /// custom-layer editor: a custom layer is a copy of a base layer plus the
    /// user's overrides.
    pub fn indices_differing_from(&self, reference: &Layer) -> Vec<usize> {
        let current = self.records();
        current
            .iter()
            .enumerate()
            .filter(|(index, record)| reference.record(*index) != Some(**record))
            .map(|(index, _)| index)
            .collect()
    }

    /// The record the device held when this layer was read.
    pub fn original_record(&self, index: usize) -> Option<[u8; 3]> {
        self.original.get(index).copied()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

fn records_of(bytes: &[u8]) -> Vec<[u8; 3]> {
    bytes
        .chunks_exact(KEY_RECORD_SIZE)
        .map(|c| [c[0], c[1], c[2]])
        .collect()
}

/// All twelve layers, as last read from the board.
#[derive(Clone, Debug, Default)]
pub struct LayerSet {
    layers: Vec<Layer>,
}

impl LayerSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    pub fn get(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn get_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|layer| layer.id == id)
    }

    pub fn insert(&mut self, layer: Layer) {
        match self.layers.iter_mut().find(|l| l.id == layer.id) {
            Some(slot) => *slot = layer,
            None => self.layers.push(layer),
        }
        self.layers.sort_by_key(|l| l.id);
    }

    pub fn ids(&self) -> Vec<LayerId> {
        self.layers.iter().map(|layer| layer.id).collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Layer> {
        self.layers.iter()
    }

    pub fn any_dirty(&self) -> bool {
        self.layers.iter().any(Layer::is_dirty)
    }

    pub fn modified_count(&self) -> usize {
        self.layers.iter().map(|l| l.changed_indices().len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank() -> Vec<u8> {
        vec![0u8; LAYER_SIZE]
    }

    #[test]
    fn layer_index_matches_the_firmware_areas() {
        assert_eq!(LayerId::new(0, 0, 0).index(), 0);
        assert_eq!(LayerId::new(0, 0, 1).index(), 1);
        assert_eq!(LayerId::new(0, 1, 0).index(), 2);
        assert_eq!(LayerId::new(0, 1, 1).index(), 3);
        assert_eq!(LayerId::new(1, 0, 0).index(), 4);
        assert_eq!(LayerId::new(2, 1, 1).index(), 11);
    }

    #[test]
    fn a_fresh_layer_is_clean_and_edits_mark_only_their_index() {
        let mut layer = Layer::from_bytes(LayerId::default(), blank()).unwrap();
        assert!(!layer.is_dirty());
        assert!(layer.changed_indices().is_empty());

        layer.set_record(5, [0x10, 0x00, 0x04]);
        assert!(layer.is_dirty());
        assert_eq!(layer.changed_indices(), vec![5]);

        layer.set_record(5, [0, 0, 0]);
        assert!(!layer.is_dirty());
    }

    #[test]
    fn a_short_layer_is_rejected() {
        assert!(Layer::from_bytes(LayerId::default(), vec![0u8; 10]).is_none());
    }

    #[test]
    fn records_round_trip_through_byte_offsets() {
        let mut bytes = blank();
        bytes[9] = 0x30;
        bytes[10] = 0xcd;
        bytes[11] = 0x00;
        let layer = Layer::from_bytes(LayerId::default(), bytes).unwrap();
        assert_eq!(layer.record(3), Some([0x30, 0xcd, 0x00]));
    }

    #[test]
    fn custom_layers_map_exactly_to_the_free_firmware_areas() {
        assert_eq!(CUSTOM_PROFILE, 3);
        assert_eq!(CUSTOM_LAYERS.map(LayerId::index), [12, 13, 14, 15]);
        for (slot, id) in CUSTOM_LAYERS.iter().enumerate() {
            assert!(id.is_custom());
            assert_eq!(id.custom_slot(), Some(slot as u8));
            assert_eq!(id.custom_label(), Some(CUSTOM_LAYER_NAMES[slot]));
        }
    }

    #[test]
    fn a_layer_set_replaces_instead_of_duplicating() {
        let mut set = LayerSet::new();
        let id = LayerId::default();
        set.insert(Layer::from_bytes(id, blank()).unwrap());
        set.insert(Layer::from_bytes(id, vec![1u8; LAYER_SIZE]).unwrap());
        assert_eq!(set.ids().len(), 1);
    }
}
