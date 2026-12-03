//! Native MCHOSE configurator UI (egui/eframe).
//!
//! Talks the ACE68 V2-III's `0x55`/`0xAA` protocol directly: reads all twelve
//! keymap areas (3 onboard profiles x Win/Mac x base/Fn), the active profile's
//! function config, and its per-key switch settings, then writes back only the
//! records that changed and verifies every write by re-reading.
//!
//! Without a board the UI still opens and renders the built-in layout so key
//! functions can be inspected offline.

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};

use crate::ace68::{Ace68Hid, KeyRecord};
use crate::custom_layers::{self, HoldBinding};
use crate::func_config::{FuncConfig, Rgb};
use crate::key_capture::{Capture, KeyEvent};
use crate::keycodes;
use crate::layers::{CUSTOM_LAYER_NAMES, CUSTOM_LAYERS, Layer, LayerId, LayerSet, PROFILE_COUNT};
use crate::travel::{RT_AREA_SIZE, TravelMap};
use crate::ui_layout::ROWS;

const ACCENT: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);
const KEY_BG: Color32 = Color32::from_rgb(0x1f, 0x24, 0x2b);
const KEY_SELECTED: Color32 = Color32::from_rgb(0x2b, 0x4c, 0x7e);
const KEY_REMAPPED: Color32 = Color32::from_rgb(0x2a, 0x3d, 0x2f);
const KEY_DISABLED: Color32 = Color32::from_rgb(0x2a, 0x1e, 0x1e);
const PANEL_BG: Color32 = Color32::from_rgb(0x14, 0x17, 0x1b);

/// Lighting effects this firmware accepts — each verified by writing it and
/// reading it back (`examples/probe_lighting.rs`).
pub const LIGHTING_EFFECTS: &[(u8, &str)] = &[
    (0, "Off"),
    (1, "Aurora"),
    (2, "Shadow Steps"),
    (3, "Tranquility"),
    (4, "Pulsation"),
    (5, "Flower Dance"),
    (6, "Tidal Rhythm"),
    (7, "Surging Tide"),
    (8, "Colourful Fountain"),
    (9, "Galaxy Roaming"),
    (10, "Spiral"),
    (11, "Surge Rhythm"),
    (12, "Ocean"),
    (13, "Ripple Dance"),
    (14, "Ripple"),
    (15, "Instant Flash"),
    (16, "Matrix Shadows"),
    (17, "Melody Piano"),
    (18, "Flow Dance"),
    (19, "Raining"),
    (20, "Stars"),
    (21, "Fireworks"),
    (22, "Ripple Flow"),
    (23, "Sword Array"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Keys,
    Lighting,
    Performance,
    Switches,
    Advanced,
    CustomFn,
    Macros,
    Verify,
}

/// A key plus a delay, as edited in the macro action list. Modifiers are
/// folded into the key event as separate modifier press/release records.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum MacroEditKind {
    Key,
    Modifier,
    Mouse,
    Delay,
}

pub struct MchoseApp {
    hid: Option<Ace68Hid>,
    device_label: String,
    layers: LayerSet,
    layer_id: LayerId,
    active_profile: u8,
    func: Option<FuncConfig>,
    func_raw: Vec<u8>,
    travel: Option<TravelMap>,
    dks: Option<Vec<u8>>,
    mt: Option<Vec<u8>>,
    tgl: Option<Vec<u8>>,
    dks_orig: Option<Vec<u8>>,
    mt_orig: Option<Vec<u8>>,
    tgl_orig: Option<Vec<u8>>,
    macros: Option<Vec<crate::macros::MacroSlot>>,
    macros_raw: Option<Vec<u8>>,
    macro_slot: usize,
    macro_name_buf: String,
    selected_key: Option<u8>,
    selected_index: Option<usize>,
    tab: Tab,
    show_picker: bool,
    picker_filter: String,
    status: String,
    confirm_reset: bool,
    /// MT area of the active profile as last read; staged bind/unbind edits
    /// live here until Apply, exactly like the other advanced-key areas.
    /// Custom-layer staging: which custom layer the bind form targets.
    bind_layer_slot: u8,
    bind_trigger: Option<u8>,
    bind_delay_ms: u16,
    /// Live key-output capture, started on demand.
    capture: Option<Capture>,
    capture_log: Vec<KeyEvent>,
}

impl Default for MchoseApp {
    fn default() -> Self {
        Self {
            hid: None,
            device_label: "No keyboard".into(),
            layers: LayerSet::new(),
            layer_id: LayerId::default(),
            active_profile: 0,
            func: None,
            func_raw: Vec::new(),
            travel: None,
            dks: None,
            mt: None,
            tgl: None,
            dks_orig: None,
            mt_orig: None,
            tgl_orig: None,
            macros: None,
            macros_raw: None,
            macro_slot: 0,
            macro_name_buf: String::new(),
            selected_key: None,
            selected_index: None,
            tab: Tab::Keys,
            show_picker: false,
            picker_filter: String::new(),
            status: "Select a key to remap it.".into(),
            confirm_reset: false,
            bind_layer_slot: 1,
            bind_trigger: None,
            bind_delay_ms: custom_layers::DEFAULT_HOLD_MS,
            capture: None,
            capture_log: Vec::new(),
        }
    }
}

impl MchoseApp {
    pub fn new() -> Self {
        let mut app = Self::default();
        // Lets a screenshot/verification run open on a specific tab
        // (`MCHOSE_UI_TAB=customfn|verify|…`) instead of always on Keys.
        app.tab = match std::env::var("MCHOSE_UI_TAB")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "lighting" => Tab::Lighting,
            "performance" => Tab::Performance,
            "switches" => Tab::Switches,
            "advanced" => Tab::Advanced,
            "macros" => Tab::Macros,
            "verify" => Tab::Verify,
            "customfn" | "custom" | "custom_fn" => Tab::CustomFn,
            _ => Tab::Keys,
        };
        app.connect();
        app
    }

    fn connect(&mut self) {
        match Ace68Hid::open_for_app() {
            Ok(hid) => {
                self.hid = Some(hid);
                self.device_label = "Ace 68 V2-III (USB)".into();
                self.reload_all();
            }
            Err(error) => {
                self.hid = None;
                self.device_label = "No keyboard".into();
                self.status = format!("Not connected ({error}).");
            }
        }
    }

    fn reload_all(&mut self) {
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        self.active_profile = hid.active_profile().unwrap_or(0);
        // Keep the layer selector on the profile that is actually in use, but
        // never yank the user off a custom layer (12–15) they are editing.
        if !self.layer_id.is_custom() {
            self.layer_id = LayerId::new(self.active_profile, self.layer_id.os, self.layer_id.kind);
        }

        let mut set = LayerSet::new();
        let mut failures: Vec<String> = Vec::new();
        // Reading 16 areas back to back can catch a stale ACK from a write that
        // is still settling; one retry pass clears that without hiding a real
        // failure (a genuinely unreadable area fails twice).
        for attempt in 0..2 {
            failures.clear();
            for profile in 0..PROFILE_COUNT {
                for os in 0..2u8 {
                    for kind in 0..2u8 {
                        let id = LayerId::new(profile, os, kind);
                        match hid.read_layer(id.index()) {
                            Ok(bytes) => {
                                if let Some(layer) = Layer::from_bytes(id, bytes) {
                                    set.insert(layer);
                                }
                            }
                            Err(error) => {
                                failures.push(format!("profile layer {}: {error}", id.index()))
                            }
                        }
                    }
                }
            }
            // Layers 12–15 are not part of any profile but are ordinary keymap
            // areas the firmware accepts writes to, so surface them alongside.
            for id in CUSTOM_LAYERS {
                match hid.read_layer(id.index()) {
                    Ok(bytes) => {
                        if let Some(layer) = Layer::from_bytes(id, bytes) {
                            set.insert(layer);
                        }
                    }
                    Err(error) => {
                        failures.push(format!("custom layer {}: {error}", id.index()))
                    }
                }
            }
            if failures.is_empty() || attempt == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        self.layers = set;
        self.reload_profile_config();
        self.reload_travel();
        self.reload_advanced();
        self.reload_macros();

        self.status = if failures.is_empty() {
            format!(
                "Connected — {} layers read, profile {} active.",
                self.layers.ids().len(),
                self.active_profile + 1
            )
        } else {
            format!(
                "Connected, but {} layer(s) failed to read: {}",
                failures.len(),
                failures.join("; ")
            )
        };
    }

    fn reload_profile_config(&mut self) {
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        let base = 64 * self.active_profile as u16;
        if let Ok(block) = hid.read_region(0x05, base, 64) {
            self.func = FuncConfig::parse(self.active_profile, &block);
            self.func_raw = block;
        }
    }

    fn reload_travel(&mut self) {
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        if let Ok(raw) = hid.read_region(0xa0, 0, RT_AREA_SIZE as u16) {
            self.travel = TravelMap::from_bytes(self.active_profile, raw);
        }
    }

    fn reload_advanced(&mut self) {
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        if let Ok(raw) = hid.read_dks(self.active_profile) {
            self.dks = Some(raw.clone());
            self.dks_orig = Some(raw);
        }
        if let Ok(raw) = hid.read_mt(self.active_profile) {
            self.mt = Some(raw.clone());
            self.mt_orig = Some(raw);
        }
        if let Ok(raw) = hid.read_tgl(self.active_profile) {
            self.tgl = Some(raw.clone());
            self.tgl_orig = Some(raw);
        }
    }

    fn current_layer(&self) -> Option<&Layer> {
        self.layers.get(self.layer_id)
    }

    /// Read and decode the active profile's macro area.
    fn reload_macros(&mut self) {
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        match hid.read_macros(self.active_profile) {
            Ok(raw) => match crate::macros::parse_area(&raw) {
                Ok(slots) => {
                    self.macros = Some(slots);
                    self.macros_raw = Some(raw);
                }
                Err(error) => self.status = format!("Macro area did not parse: {error}"),
            },
            Err(error) => self.status = format!("Macro area read failed: {error}"),
        }
    }

    fn macros_dirty(&self) -> bool {
        let (Some(slots), Some(raw)) = (self.macros.as_ref(), self.macros_raw.as_ref()) else {
            return false;
        };
        match crate::macros::pack_area(slots) {
            Ok(packed) => packed != *raw,
            Err(_) => true,
        }
    }

    fn index_at(&self, position: u8) -> Option<usize> {
        crate::models::ace68_v2::key_index(position)
    }

    // ---------- custom Fn layers (12–15) ----------

    /// Base layer and MT area the custom-layer tools edit — both are the
    /// staged copies, so a bind shows up as dirty and commits on Apply.
    /// The base layer is read from the layer set itself rather than cached, so
    /// an edit made on the Keys tab is never overwritten by a stale copy.
    fn custom_inputs(&self) -> Option<(&[u8], &[u8])> {
        let base = self.base_layer()?;
        let mt = self.mt.as_deref()?;
        Some((base, mt))
    }

    /// The active profile's Windows base layer, as currently staged.
    fn base_layer(&self) -> Option<&[u8]> {
        Some(self.layers.get(LayerId::new(self.active_profile, 0, 0))?.bytes())
    }

    /// The staged base layer as an owned copy, for editing.
    fn base_bytes(&self) -> Option<Vec<u8>> {
        self.base_layer().map(|bytes| bytes.to_vec())
    }

    fn custom_bindings(&self) -> Vec<HoldBinding> {
        match self.custom_inputs() {
            Some((base, mt)) => custom_layers::bindings(base, mt),
            None => Vec::new(),
        }
    }

    /// Reverse lookup: keymap record index → the printed key name.
    fn index_label(&self, index: usize) -> String {
        for row in ROWS {
            for key in *row {
                if self.index_at(key.position) == Some(index) {
                    return format!("{}", key.label);
                }
            }
        }
        format!("idx {index}")
    }

    /// Stage a bind: trigger key holds `slot`'s custom layer.
    fn stage_bind(&mut self, position: u8, slot: u8) -> Result<(), String> {
        let Some(index) = self.index_at(position) else {
            return Err("that key is not addressable on the base layer".into());
        };
        let layer = crate::layers::custom_layer_index(slot);
        let mut base = self.base_bytes().ok_or("connect the keyboard first")?;
        let mut mt = self
            .mt
            .clone()
            .ok_or("the MT area was not read from the board")?;
        let bound = custom_layers::bind(&mut base, &mut mt, index, layer, self.bind_delay_ms)?;
        self.mt = Some(mt);
        if let Some(layer) = self.layers.get_mut(LayerId::new(self.active_profile, 0, 0)) {
            layer.replace(base);
        }
        self.status = format!(
            "Staged: {} holds {} (MT slot {}). Apply to write it.",
            self.index_label(bound.trigger_index),
            CUSTOM_LAYER_NAMES[slot as usize],
            bound.slot
        );
        Ok(())
    }

    /// Stage an unbind: the trigger goes back to its real key.
    fn stage_unbind(&mut self, index: usize) -> Result<(), String> {
        let mut base = self.base_bytes().ok_or("connect the keyboard first")?;
        let mut mt = self
            .mt
            .clone()
            .ok_or("the MT area was not read from the board")?;
        let restored = custom_layers::unbind(&mut base, &mut mt, index)?;
        self.mt = Some(mt);
        if let Some(layer) = self.layers.get_mut(LayerId::new(self.active_profile, 0, 0)) {
            layer.replace(base);
        }
        self.status = format!(
            "Staged: {} restored to {:02x?}. Apply to write it.",
            self.index_label(index),
            restored
        );
        Ok(())
    }

    /// Stage a seed: copy the base layer into a custom layer so unbound keys
    /// keep their normal output while the layer is held.
    fn stage_seed(&mut self, slot: u8) -> Result<(), String> {
        let base = self.base_bytes().ok_or("connect the keyboard first")?;
        let id = crate::layers::CUSTOM_LAYERS[slot as usize];
        let Some(layer) = self.layers.get_mut(id) else {
            return Err("custom layer was not read from the board".into());
        };
        let mut seeded = layer.bytes().to_vec();
        if !custom_layers::seed(&mut seeded, &base) {
            return Err("layer buffers are the wrong size".into());
        }
        layer.replace(seeded);
        self.status = format!(
            "Staged: {} seeded from the base layer with Fn repointed at the stock layer. Apply to write it.",
            CUSTOM_LAYER_NAMES[slot as usize]
        );
        Ok(())
    }

    /// Records where a custom layer overrides the base layer it was seeded from.
    fn custom_overrides(&self, slot: u8) -> Vec<usize> {
        let Some(base) = self.base_layer() else {
            return Vec::new();
        };
        let id = crate::layers::CUSTOM_LAYERS[slot as usize];
        let Some(layer) = self.layers.get(id) else {
            return Vec::new();
        };
        custom_layers::differing_indices(layer.bytes(), base)
    }

    fn record_at(&self, position: u8) -> Option<[u8; 3]> {
        let index = self.index_at(position)?;
        self.current_layer()?.record(index)
    }

    fn func_dirty(&self) -> bool {
        let Some(func) = self.func else {
            return false;
        };
        if self.func_raw.is_empty() {
            return false;
        }
        let mut block = self.func_raw.clone();
        func.apply(&mut block);
        block != self.func_raw
    }

    fn travel_dirty(&self) -> bool {
        self.travel.as_ref().is_some_and(TravelMap::is_dirty)
    }

    fn advanced_dirty(&self) -> bool {
        (self.dks.is_some() && self.dks != self.dks_orig)
            || (self.mt.is_some() && self.mt != self.mt_orig)
            || (self.tgl.is_some() && self.tgl != self.tgl_orig)
    }

    fn anything_dirty(&self) -> bool {
        self.layers.any_dirty()
            || self.func_dirty()
            || self.travel_dirty()
            || self.advanced_dirty()
            || self.macros_dirty()
    }

    // ---------- apply ----------

    fn apply_all(&mut self) {
        if self.hid.is_none() {
            self.status = "Not connected — nothing to apply.".into();
            return;
        }
        let mut notes: Vec<String> = Vec::new();

        // The MT area must land before any keymap record that points at a slot
        // in it, so a freshly bound trigger never references an empty slot.
        if self.advanced_dirty() {
            match self.apply_advanced() {
                Ok(()) => notes.push("advanced keys written".into()),
                Err(error) => notes.push(error),
            }
        }
        match self.apply_layers() {
            Ok(0) => {}
            Ok(count) => notes.push(format!("{count} key(s) written")),
            Err(error) => notes.push(error),
        }
        if self.func_dirty() {
            match self.apply_func() {
                Ok(()) => notes.push("lighting/performance written".into()),
                Err(error) => notes.push(error),
            }
        }
        if self.travel_dirty() {
            match self.apply_travel() {
                Ok(count) => notes.push(format!("{count} switch record(s) written")),
                Err(error) => notes.push(error),
            }
        }
        if self.macros_dirty() {
            match self.apply_macros() {
                Ok(count) => notes.push(format!("macro area written ({count} slots used)")),
                Err(error) => notes.push(error),
            }
        }

        let result = if notes.is_empty() {
            "Nothing to apply — no changes.".into()
        } else {
            notes.join("; ")
        };
        self.reload_all();
        // Reload overwrites status with its generic connection message, so the
        // Apply result has to be restored afterwards. Hiding a macro write
        // failure behind "Connected" was what made blank slots look saved.
        self.status = result;
    }

    fn apply_layers(&mut self) -> Result<usize, String> {
        let Some(hid) = self.hid.as_ref() else {
            return Err("not connected".into());
        };
        let mut pending: Vec<(LayerId, usize, [u8; 3])> = Vec::new();
        for layer in self.layers.iter() {
            for index in layer.changed_indices() {
                if let Some(record) = layer.record(index) {
                    pending.push((layer.id, index, record));
                }
            }
        }

        let mut applied = 0usize;
        let mut failures: Vec<String> = Vec::new();
        for (id, index, record) in pending {
            let rec = KeyRecord {
                key_type: record[0],
                code1: record[1],
                code2: record[2],
            };
            match hid.remap_key(id.index(), index, rec) {
                Ok(()) => applied += 1,
                Err(error) => failures.push(format!(
                    "profile {} {} {} idx {index}: {error}",
                    id.profile + 1,
                    id.os_label(),
                    id.kind_label()
                )),
            }
        }

        if failures.is_empty() {
            Ok(applied)
        } else {
            Err(format!(
                "{applied} key(s) written, {} failed ({})",
                failures.len(),
                failures.join(", ")
            ))
        }
    }

    fn apply_func(&mut self) -> Result<(), String> {
        let Some(hid) = self.hid.as_ref() else {
            return Err("not connected".into());
        };
        let Some(func) = self.func else {
            return Err("no function config loaded".into());
        };
        let mut block = self.func_raw.clone();
        if !func.apply(&mut block) {
            return Err("function config block is malformed".into());
        }
        let base = 64 * self.active_profile as u16;
        hid.write_region(0x06, base, &block)
            .map_err(|e| format!("function config write failed: {e}"))?;
        std::thread::sleep(std::time::Duration::from_millis(350));
        let back = hid
            .read_region(0x05, base, 64)
            .map_err(|e| format!("function config read-back failed: {e}"))?;
        if back == block {
            Ok(())
        } else {
            Err("function config read-back mismatch".into())
        }
    }

    fn apply_travel(&mut self) -> Result<usize, String> {
        let Some(hid) = self.hid.as_ref() else {
            return Err("not connected".into());
        };
        let Some(travel) = self.travel.as_ref() else {
            return Err("no switch settings loaded".into());
        };
        let changed_keys = travel.changed_ranges(8).len();
        for (offset, len) in travel.changed_ranges(56) {
            let start = offset as usize;
            hid.write_region(0xa1, offset, &travel.bytes()[start..start + len])
                .map_err(|e| format!("switch write failed at {offset}: {e}"))?;
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        let back = hid
            .read_region(0xa0, 0, RT_AREA_SIZE as u16)
            .map_err(|e| format!("switch read-back failed: {e}"))?;
        if back == travel.bytes() {
            Ok(changed_keys)
        } else {
            Err("switch read-back mismatch".into())
        }
    }

    fn apply_advanced(&mut self) -> Result<(), String> {
        let Some(hid) = self.hid.as_ref() else {
            return Err("not connected".into());
        };
        if let Some(dks) = self.dks.as_ref() {
            if self.dks_orig.as_ref() != Some(dks) {
                hid.write_dks(self.active_profile, dks)
                    .map_err(|e| format!("DKS write failed: {e}"))?;
            }
        }
        if let Some(mt) = self.mt.as_ref() {
            if self.mt_orig.as_ref() != Some(mt) {
                hid.write_mt(self.active_profile, mt)
                    .map_err(|e| format!("MT write failed: {e}"))?;
            }
        }
        if let Some(tgl) = self.tgl.as_ref() {
            if self.tgl_orig.as_ref() != Some(tgl) {
                hid.write_tgl(self.active_profile, tgl)
                    .map_err(|e| format!("TGL write failed: {e}"))?;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        Ok(())
    }

    /// Repack the macro area and write it to the active profile, verified by
    /// `Ace68Hid::write_macros`'s read-back.
    fn apply_macros(&mut self) -> Result<usize, String> {
        let Some(hid) = self.hid.as_ref() else {
            return Err("not connected".into());
        };
        let Some(slots) = self.macros.as_ref() else {
            return Err("no macros loaded".into());
        };
        let packed = crate::macros::pack_area(slots).map_err(|e| format!("macro pack: {e}"))?;
        hid.write_macros(self.active_profile, &packed)
            .map_err(|e| format!("macro write failed: {e}"))?;
        Ok(slots.iter().filter(|slot| !slot.is_empty()).count())
    }

    fn switch_active_profile(&mut self, profile: u8) {
        if self.hid.is_none() {
            self.status = "Not connected.".into();
            return;
        }
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        match hid.switch_profile(profile) {
            Ok(()) => {
                self.active_profile = profile;
                self.layer_id = LayerId::new(profile, self.layer_id.os, self.layer_id.kind);
                self.reload_profile_config();
                self.reload_travel();
                self.reload_advanced();
                self.reload_macros();
                self.status = format!("Switched to profile {}.", profile + 1);
            }
            Err(error) => self.status = format!("Profile switch failed: {error}"),
        }
    }

    fn restore_factory(&mut self) {
        if self.hid.is_none() {
            self.status = "Not connected.".into();
            return;
        }
        let Some(hid) = self.hid.as_ref() else {
            return;
        };
        match hid.restore_factory_settings(255) {
            Ok(()) => {
                self.confirm_reset = false;
                self.status = "Factory settings restored.".into();
                self.reload_all();
            }
            Err(error) => self.status = format!("Factory reset failed: {error}"),
        }
    }

    // ---------- UI ----------

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("MCHOSE").strong());
            ui.label(RichText::new("Ace 68 V2-III").color(Color32::GRAY));
            ui.separator();
            let color = if self.hid.is_some() {
                Color32::from_rgb(0x66, 0xbb, 0x6a)
            } else {
                Color32::from_rgb(0xd0, 0xa0, 0x4a)
            };
            ui.label(RichText::new(&self.device_label).color(color));

            if ui.button("Reconnect").clicked() {
                self.connect();
            }
            if self.hid.is_some() && ui.button("Reload").clicked() {
                self.reload_all();
            }

            ui.separator();
            ui.label("Profile");
            for profile in 0..PROFILE_COUNT {
                let selected = profile == self.active_profile;
                if ui
                    .selectable_label(selected, format!("{}", profile + 1))
                    .clicked()
                    && !selected
                {
                    self.switch_active_profile(profile);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dirty = self.anything_dirty();
                let apply = egui::Button::new(
                    RichText::new(if dirty { "Apply *" } else { "Apply" }).color(Color32::WHITE),
                )
                .fill(if dirty { ACCENT } else { Color32::DARK_GRAY });
                if ui.add(apply).clicked() {
                    self.apply_all();
                }
            });
        });

        ui.horizontal(|ui| {
            for (label, tab) in [
                ("Keys", Tab::Keys),
                ("Custom Fn", Tab::CustomFn),
                ("Lighting", Tab::Lighting),
                ("Performance", Tab::Performance),
                ("Switches", Tab::Switches),
                ("Advanced", Tab::Advanced),
                ("Macros", Tab::Macros),
                ("Verify", Tab::Verify),
            ] {
                if ui.selectable_label(self.tab == tab, label).clicked() {
                    self.tab = tab;
                }
            }
            if self.tab == Tab::Keys {
                ui.separator();
                ui.label("Layer");
                for os in 0..2u8 {
                    for kind in 0..2u8 {
                        let id = LayerId::new(self.active_profile, os, kind);
                        let label = format!("{} {}", id.os_label(), id.kind_label());
                        if ui.selectable_label(self.layer_id == id, label).clicked() {
                            self.layer_id = id;
                            self.selected_key = None;
                            self.selected_index = None;
                        }
                    }
                }
                ui.separator();
                for id in CUSTOM_LAYERS {
                    let Some(label) = id.custom_label() else {
                        continue;
                    };
                    if ui.selectable_label(self.layer_id == id, label).clicked() {
                        self.layer_id = id;
                        self.selected_key = None;
                        self.selected_index = None;
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.confirm_reset {
                    if ui
                        .button(
                            RichText::new("Confirm factory reset")
                                .color(Color32::from_rgb(0xe0, 0x6c, 0x6c)),
                        )
                        .clicked()
                    {
                        self.restore_factory();
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm_reset = false;
                    }
                } else if ui.button("Factory reset").clicked() {
                    self.confirm_reset = true;
                }
            });
        });
    }

    fn key_label(&self, label: &str, position: u8) -> String {
        let Some(record) = self.record_at(position) else {
            return label.to_string();
        };
        // Only relabel a key when its record differs from the physical default
        // for that position; otherwise the cap keeps its printed legend.
        if Some(record) == default_record(position) {
            return label.to_string();
        }
        // A named function replaces the legend when we recognise it; unknown
        // records keep the legend rather than leaking raw bytes onto the cap.
        match name_record(record) {
            Some(name) if !name.starts_with("type 0x") => name,
            _ => format!("{label} (custom)"),
        }
    }

    /// The Fn-layer function of the same physical key, shown under the base
    /// label the way the vendor UI prints two legends per cap. `None` when the
    /// Fn layer holds the same record as the base layer.
    fn fn_label(&self, position: u8) -> Option<String> {
        if self.layer_id.kind != 0 || self.layer_id.is_custom() {
            return None;
        }
        let index = self.index_at(position)?;
        let fn_id = LayerId::new(self.layer_id.profile, self.layer_id.os, 1);
        let fn_record = self.layers.get(fn_id)?.record(index)?;
        let base_record = self.record_at(position)?;
        if fn_record == base_record {
            return None;
        }
        // A "no function on this Fn layer" sentinel adds nothing to the cap.
        if fn_record[0] == 0xf0
            && matches!(
                fn_record[1],
                0x08 | 0x2f | 0x32 | 0x33 | 0x35 | 0x36 | 0x37 | 0x3e
            )
        {
            return None;
        }
        match name_record(fn_record) {
            Some(name) if !name.starts_with("type 0x") => Some(name),
            _ => None,
        }
    }

    fn key_fill(&self, position: u8) -> Color32 {
        let Some(index) = self.index_at(position) else {
            return Color32::from_rgb(0x25, 0x25, 0x28);
        };
        if self.selected_key == Some(position) {
            return KEY_SELECTED;
        }
        let changed = self
            .current_layer()
            .is_some_and(|layer| layer.changed_indices().contains(&index));
        if changed {
            return ACCENT;
        }
        match self.record_at(position) {
            Some([0xf3, _, _] | [0xff, _, _]) => KEY_DISABLED,
            Some([0, 0, 0]) | None => KEY_BG,
            Some(_) => KEY_REMAPPED,
        }
    }

    fn keyboard_view(&mut self, ui: &mut egui::Ui) {
        let unit = (ui.available_width() / 16.0).clamp(26.0, 56.0);
        let key_size = Vec2::new(unit - 4.0, unit - 4.0);
        for row in ROWS {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for key in *row {
                    let remappable = self.index_at(key.position).is_some();
                    let fill = self.key_fill(key.position);
                    let label = self.key_label(key.label, key.position);
                    // On a base layer, small-print the Fn-layer function under
                    // the base label, exactly like the vendor UI prints two
                    // legends per keycap.
                    let fn_legend = self.fn_label(key.position);
                    let text = match &fn_legend {
                        Some(fn_text) => format!("{label}\n{fn_text}"),
                        None => label,
                    };
                    let button = egui::Button::new(
                        RichText::new(text)
                            .size(if fn_legend.is_some() {
                                if unit > 40.0 { 10.0 } else { 8.0 }
                            } else if unit > 40.0 {
                                12.0
                            } else {
                                10.0
                            })
                            .color(Color32::from_rgb(0xe8, 0xe8, 0xe8)),
                    )
                    .fill(fill)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x35, 0x3b, 0x44)))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(key.width * unit - 4.0, key_size.y));
                    let response = ui.add(button);
                    if remappable {
                        if response.clicked() {
                            self.selected_key = Some(key.position);
                            self.selected_index = self.index_at(key.position);
                            self.show_picker = true;
                            self.picker_filter.clear();
                        }
                    } else {
                        response.on_hover_text("not addressable on this layer");
                    }
                }
            });
        }
    }

    fn picker(&mut self, ctx: &egui::Context) {
        if !self.show_picker {
            return;
        }
        let (Some(position), Some(index)) = (self.selected_key, self.selected_index) else {
            self.show_picker = false;
            return;
        };
        let mut close = false;
        let mut chosen: Option<[u8; 3]> = None;
        let mut restore = false;

        egui::Window::new(format!(
            "Key {} — record {index} ({})",
            position,
            self.layer_id.kind_label()
        ))
        .collapsible(false)
        .resizable(true)
        .default_width(620.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Filter:");
                ui.text_edit_singleline(&mut self.picker_filter);
                if ui.button("Clear").clicked() {
                    self.picker_filter.clear();
                }
            });
            ui.separator();
            let needle = self.picker_filter.to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(380.0)
                .show(ui, |ui| {
                    for (group, keys) in keycodes::GROUPS {
                        let matching: Vec<&keycodes::FnKey> = keys
                            .iter()
                            .filter(|key| {
                                needle.is_empty()
                                    || key.label.to_lowercase().contains(&needle)
                                    || group.to_lowercase().contains(&needle)
                            })
                            .collect();
                        if matching.is_empty() {
                            continue;
                        }
                        ui.collapsing(*group, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for key in matching {
                                    if ui.button(key.label).clicked() {
                                        let record = key.record;
                                        chosen =
                                            Some([record.key_type, record.code1, record.code2]);
                                    }
                                }
                            });
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Restore default").clicked() {
                    restore = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });

        if restore {
            if let Some(layer) = self.layers.get_mut(self.layer_id)
                && let Some(original) = layer.original_record(index)
            {
                layer.set_record(index, original);
            }
            self.status = format!("Record {index} restored to the device's value.");
            close = true;
        }
        if let Some(record) = chosen {
            if let Some(layer) = self.layers.get_mut(self.layer_id) {
                layer.set_record(index, record);
            }
            self.status = format!(
                "Record {index} → {}",
                keycodes::label_for(KeyRecord {
                    key_type: record[0],
                    code1: record[1],
                    code2: record[2],
                })
                .unwrap_or("custom")
            );
            close = true;
        }
        if close {
            self.show_picker = false;
        }
    }

    fn lighting_tab(&mut self, ui: &mut egui::Ui) {
        let Some(mut func) = self.func else {
            ui.label("No function config loaded — connect the keyboard.");
            return;
        };
        ui.heading("Lighting");
        ui.add_space(4.0);

        egui::Grid::new("lighting").num_columns(2).show(ui, |ui| {
            ui.label("Main effect");
            egui::ComboBox::from_id_salt("effect")
                .selected_text(effect_name(func.main_effect))
                .show_ui(ui, |ui| {
                    for (id, name) in LIGHTING_EFFECTS {
                        ui.selectable_value(&mut func.main_effect, *id, *name);
                    }
                });
            ui.end_row();

            ui.label("Brightness");
            ui.add(egui::Slider::new(&mut func.main_brightness, 0..=100));
            ui.end_row();

            ui.label("Speed");
            ui.add(egui::Slider::new(&mut func.main_speed, 0..=4));
            ui.end_row();

            ui.label("Colour");
            let mut rgb = [func.main_colour.r, func.main_colour.g, func.main_colour.b];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                func.main_colour = Rgb::new(rgb[0], rgb[1], rgb[2]);
            }
            ui.end_row();

            ui.label("Single colour");
            ui.checkbox(&mut func.main_color_disabled, "ignore effect colour");
            ui.end_row();

            ui.label("Side effect");
            ui.add(egui::Slider::new(&mut func.side_effect, 0..=5));
            ui.end_row();

            ui.label("Side brightness");
            ui.add(egui::Slider::new(&mut func.side_brightness, 0..=100));
            ui.end_row();

            ui.label("Side speed");
            ui.add(egui::Slider::new(&mut func.side_speed, 0..=4));
            ui.end_row();

            ui.label("Side colour");
            let mut rgb = [func.side_colour.r, func.side_colour.g, func.side_colour.b];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                func.side_colour = Rgb::new(rgb[0], rgb[1], rgb[2]);
            }
            ui.end_row();
        });

        if self.func != Some(func) {
            self.func = Some(func);
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new("Lighting is stored in the active profile's function config.")
                .small()
                .color(Color32::GRAY),
        );
    }

    fn performance_tab(&mut self, ui: &mut egui::Ui) {
        let Some(mut func) = self.func else {
            ui.label("No function config loaded — connect the keyboard.");
            return;
        };
        ui.heading("Performance");
        ui.add_space(4.0);

        egui::Grid::new("perf").num_columns(2).show(ui, |ui| {
            ui.label("Report rate");
            egui::ComboBox::from_id_salt("rate")
                .selected_text(rate_name(func.report_rate))
                .show_ui(ui, |ui| {
                    for (value, name) in [
                        (0u8, "1000 Hz"),
                        (1, "500 Hz"),
                        (2, "250 Hz"),
                        (3, "125 Hz"),
                        (4, "8000 Hz"),
                        (5, "4000 Hz"),
                        (6, "2000 Hz"),
                    ] {
                        ui.selectable_value(&mut func.report_rate, value, name);
                    }
                });
            ui.end_row();

            ui.label("Debounce");
            ui.add(egui::Slider::new(&mut func.debounce_level, 0..=7));
            ui.end_row();

            ui.label("Dead zone");
            ui.add(egui::Slider::new(&mut func.dead_zone, 0..=255));
            ui.end_row();

            ui.label("Fast trigger");
            ui.checkbox(&mut func.tachyon_mode, "tachyon mode");
            ui.end_row();

            ui.label("Bottom-out RT");
            ui.checkbox(&mut func.bottom_rt, "rapid trigger at bottom");
            ui.end_row();

            ui.label("RT smart");
            ui.add(egui::Slider::new(&mut func.rt_smart, 0..=255));
            ui.end_row();

            ui.label("Travel check");
            ui.checkbox(&mut func.travel_check, "verify per-key travel");
            ui.end_row();

            ui.label("Lock Win key");
            ui.checkbox(&mut func.lock_win, "disable the Windows key");
            ui.end_row();

            ui.label("Lock Alt+Tab");
            ui.checkbox(&mut func.lock_alt_tab, "block Alt+Tab");
            ui.end_row();

            ui.label("Lock Alt+F4");
            ui.checkbox(&mut func.lock_alt_f4, "block Alt+F4");
            ui.end_row();
        });

        if self.func != Some(func) {
            self.func = Some(func);
        }
        ui.add_space(8.0);
        if let Some(func) = self.func {
            ui.label(
                RichText::new(format!(
                    "Profile {} · battery {}%{} · work mode {} · sleep {}",
                    func.profile + 1,
                    func.battery_percent,
                    if func.charging { " (charging)" } else { "" },
                    func.work_mode,
                    func.sleep_time
                ))
                .small()
                .color(Color32::GRAY),
            );
        }
    }

    fn switches_tab(&mut self, ui: &mut egui::Ui) {
        let selected = self.selected_index;
        let Some(travel) = self.travel.as_mut() else {
            ui.label("No switch settings loaded — connect the keyboard.");
            return;
        };

        ui.horizontal(|ui| {
            ui.heading("Per-key switches");
            ui.separator();
            ui.label(
                RichText::new("pick a key on the Keys tab to edit it here")
                    .small()
                    .color(Color32::GRAY),
            );
        });
        ui.add_space(4.0);

        let mut all_actuation = travel.get(0).map(|config| config.actuation).unwrap_or(150);
        let mut set_all = false;
        ui.horizontal(|ui| {
            ui.label("All keys:");
            ui.add(egui::Slider::new(&mut all_actuation, 1..=400).text("actuation"));
            if ui.button("Apply to all").clicked() {
                set_all = true;
            }
        });
        if set_all {
            let changed = travel.set_all_actuation(all_actuation);
            self.status = format!("{changed} key(s) will be set to actuation {all_actuation}.");
        }
        ui.separator();

        let Some(index) = selected else {
            ui.label("Select a key to edit its switch settings.");
            return;
        };
        let Some(mut config) = travel.get(index) else {
            ui.label(format!("Record {index} has no switch settings."));
            return;
        };

        egui::Grid::new("switches").num_columns(2).show(ui, |ui| {
            ui.label("Record");
            ui.label(format!("{index}"));
            ui.end_row();

            ui.label("Actuation");
            ui.add(egui::Slider::new(&mut config.actuation, 1..=400));
            ui.end_row();

            ui.label("Rapid trigger press");
            ui.add(egui::Slider::new(&mut config.rt_press, 1..=400));
            ui.end_row();

            ui.label("Rapid trigger release");
            ui.add(egui::Slider::new(&mut config.rt_release, 1..=400));
            ui.end_row();

            ui.label("Press dead zone");
            ui.add(egui::Slider::new(&mut config.press_deadzone, 0..=127));
            ui.end_row();

            ui.label("Release dead zone");
            ui.add(egui::Slider::new(&mut config.release_deadzone, 0..=127));
            ui.end_row();

            ui.label("Press precision");
            ui.add(egui::Slider::new(&mut config.press_precision, 0..=3));
            ui.end_row();

            ui.label("Release precision");
            ui.add(egui::Slider::new(&mut config.release_precision, 0..=3));
            ui.end_row();

            ui.label("Key mode");
            ui.add(egui::Slider::new(&mut config.key_mode, 0..=15));
            ui.end_row();
        });

        if travel.get(index) != Some(config) {
            travel.set(index, config);
        }
    }

    fn advanced_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Advanced keys");
        ui.label(
            RichText::new(
                "Select a key on the Keys tab, then bind Rapid trigger, Snap tap, Hold/tap, Toggle, or Dynamic keystroke.",
            )
            .small()
            .color(Color32::GRAY),
        );
        ui.add_space(6.0);

        let Some(index) = self.selected_index else {
            ui.label("No key selected. Pick a key on the Keys tab first.");
            return;
        };
        ui.label(format!("Selected record index: {index}"));

        // ---------- Rapid trigger ----------
        ui.collapsing("Rapid trigger", |ui| {
            ui.label("Per-key rapid-trigger distances live on the Switches tab.");
            if let Some(travel) = self.travel.as_ref()
                && let Some(sw) = travel.get(index)
            {
                ui.label(format!(
                    "Current: press {} · release {} · actuation {}",
                    sw.rt_press, sw.rt_release, sw.actuation
                ));
            }
            if ui.button("Open Switches tab").clicked() {
                self.tab = Tab::Switches;
            }
        });

        // ---------- Hold/tap (MT) ----------
        if self.mt.is_some() {
            ui.collapsing("Hold/tap (MT)", |ui| {
                let mut slot_idx = 0usize;
                // Find a slot already bound to this key, if any.
                if let Some(layer) = self.layers.get(self.layer_id)
                    && let Some(rec) = layer.record(index)
                    && rec[0] == 0x92
                {
                    slot_idx = rec[1] as usize;
                }
                ui.horizontal(|ui| {
                    ui.label("Slot");
                    ui.add(egui::DragValue::new(&mut slot_idx).range(0..=41));
                });
                let offset = slot_idx * 6;
                let mut slot =
                    crate::advanced::MtSlot::decode(&self.mt.as_ref().unwrap()[offset..offset + 6])
                        .unwrap_or_else(|| crate::advanced::MtSlot {
                            click: KeyRecord {
                                key_type: 0x10,
                                code1: 0,
                                code2: 0x39,
                            },
                            down: KeyRecord {
                                key_type: 0x32,
                                code1: 0x01,
                                code2: 0,
                            },
                            delay_ms: 200,
                        });
                ui.horizontal(|ui| {
                    ui.label("Tap key");
                    record_editor(ui, &mut slot.click);
                });
                ui.horizontal(|ui| {
                    ui.label("Hold key");
                    record_editor(ui, &mut slot.down);
                    ui.label(
                        RichText::new(
                            "0x21 = macro slot (c1+1), tap a normal key, hold plays the macro",
                        )
                        .small()
                        .color(Color32::GRAY),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Delay (ms)");
                    ui.add(egui::DragValue::new(&mut slot.delay_ms).range(0..=2550));
                });
                let mut bytes = self.mt.take().unwrap();
                bytes[offset..offset + 6].copy_from_slice(&slot.encode());
                self.mt = Some(bytes);
                if ui.button("Bind to selected key").clicked() {
                    if let Some(layer) = self.layers.get_mut(self.layer_id) {
                        layer.set_record(index, [0x92, slot_idx as u8, (slot.delay_ms / 10) as u8]);
                    }
                    self.status = format!("MT slot {slot_idx} bound to record {index}.");
                }
            });
        }

        // ---------- Toggle (TGL) ----------
        if self.tgl.is_some() {
            ui.collapsing("Toggle (TGL)", |ui| {
                let mut slot_idx = 0usize;
                if let Some(layer) = self.layers.get(self.layer_id)
                    && let Some(rec) = layer.record(index)
                    && rec[0] == 0x91
                {
                    slot_idx = rec[1] as usize;
                }
                ui.horizontal(|ui| {
                    ui.label("Slot");
                    ui.add(egui::DragValue::new(&mut slot_idx).range(0..=41));
                });
                let offset = slot_idx * 3;
                let mut slot = crate::advanced::TglSlot::decode(
                    &self.tgl.as_ref().unwrap()[offset..offset + 3],
                )
                .unwrap_or_else(|| crate::advanced::TglSlot {
                    key: KeyRecord {
                        key_type: 0x10,
                        code1: 0,
                        code2: 0x39,
                    },
                });
                ui.horizontal(|ui| {
                    ui.label("Toggled key");
                    record_editor(ui, &mut slot.key);
                });
                let mut bytes = self.tgl.take().unwrap();
                bytes[offset..offset + 3].copy_from_slice(&slot.encode());
                self.tgl = Some(bytes);
                if ui.button("Bind to selected key").clicked() {
                    if let Some(layer) = self.layers.get_mut(self.layer_id) {
                        layer.set_record(index, [0x91, slot_idx as u8, 0]);
                    }
                    self.status = format!("TGL slot {slot_idx} bound to record {index}.");
                }
            });
        }

        // ---------- Snap tap (SOCD) ----------
        ui.collapsing("Snap tap (SOCD)", |ui| {
            let mut other = index;
            let mut slot_idx = 0usize;
            if let Some(layer) = self.layers.get(self.layer_id)
                && let Some(rec) = layer.record(index)
                && rec[0] == 0x94
            {
                other = rec[2] as usize;
                slot_idx = rec[1] as usize;
            }
            ui.horizontal(|ui| {
                ui.label("Paired record index");
                ui.add(egui::DragValue::new(&mut other).range(0..=127));
            });
            ui.horizontal(|ui| {
                ui.label("Slot / priority");
                ui.add(egui::DragValue::new(&mut slot_idx).range(0..=127));
            });
            if ui.button("Bind SOCD pair").clicked() {
                if let Some(layer) = self.layers.get_mut(self.layer_id) {
                    layer.set_record(index, [0x94, slot_idx as u8, other as u8]);
                    layer.set_record(other, [0x94, slot_idx as u8, index as u8]);
                }
                self.status = format!("SOCD pair bound: {index} ↔ {other}.");
            }
        });

        // ---------- Dynamic keystroke (DKS) ----------
        if self.dks.is_some() {
            ui.collapsing("Dynamic keystroke (DKS)", |ui| {
                let mut slot_idx = 0usize;
                if let Some(layer) = self.layers.get(self.layer_id)
                    && let Some(rec) = layer.record(index)
                    && rec[0] == 0x90
                {
                    slot_idx = rec[1] as usize;
                }
                ui.horizontal(|ui| {
                    ui.label("Slot");
                    ui.add(egui::DragValue::new(&mut slot_idx).range(0..=31));
                });
                let offset = slot_idx * 24;
                let mut slot = crate::advanced::DksSlot::decode(
                    &self.dks.as_ref().unwrap()[offset..offset + 24],
                )
                .unwrap_or_else(crate::advanced::DksSlot::empty);
                for i in 0..4 {
                    ui.horizontal(|ui| {
                        ui.label(format!("Point {}", i + 1));
                        ui.add(egui::DragValue::new(&mut slot.points[i]).range(0..=100));
                        ui.label("Action");
                        let mut rec = slot.actions[i].unwrap_or(KeyRecord {
                            key_type: 0xff,
                            code1: 0,
                            code2: 0,
                        });
                        record_editor(ui, &mut rec);
                        slot.actions[i] = if rec.key_type == 0xff {
                            None
                        } else {
                            Some(rec)
                        };
                    });
                }
                let mut bytes = self.dks.take().unwrap();
                bytes[offset..offset + 24].copy_from_slice(&slot.encode());
                self.dks = Some(bytes);
                if ui.button("Bind to selected key").clicked() {
                    if let Some(layer) = self.layers.get_mut(self.layer_id) {
                        layer.set_record(index, [0x90, slot_idx as u8, 0]);
                    }
                    self.status = format!("DKS slot {slot_idx} bound to record {index}.");
                }
            });
        }

        // ---------- Second Fn-style layer on any key ----------
        ui.collapsing("Hold a custom layer on any key", |ui| {
            let bound = self.custom_bindings();
            ui.label(
                RichText::new(match bound.len() {
                    0 => "No key holds a custom layer yet. Layers 12–15 are free: bind any key to hold one and it becomes a second, independent Fn.".to_string(),
                    n => format!(
                        "{n} key(s) hold a custom layer: {}",
                        bound
                            .iter()
                            .map(|binding| format!(
                                "{} → {}",
                                self.index_label(binding.trigger_index),
                                CUSTOM_LAYER_NAMES[binding.custom_slot() as usize]
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                })
                .small()
                .color(Color32::GRAY),
            );
            ui.label(
                RichText::new(
                    "Onboard — stored in the board's own flash via MT + `f0 ff 12..15`, no firmware patch and no background software. Edit the layer contents on the Keys tab.",
                )
                .small()
                .color(Color32::GRAY),
            );
            if ui.button("Open Custom Fn tab").clicked() {
                self.tab = Tab::CustomFn;
            }
        });

        ui.separator();
        ui.label(
            RichText::new(
                "Custom Unicode symbols (superscript etc.) are not native HID keycodes on this firmware. Build them as a macro on the Macros tab that types your OS's Unicode sequence (e.g. Alt + numpad code).",
            )
            .small()
            .color(Color32::GRAY),
        );
    }

    // ---------- Custom Fn layers (keymap areas 12–15) ----------

    fn custom_fn_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Custom Fn layers");
        ui.label(
            RichText::new(
                "The firmware's keymap holds 16 areas but profiles only use 0–11. Areas 12–15 are free, and the Fn record `f0 ff LL` takes its layer index with no clamp — so binding a key as MT(tap = itself, hold = 12–15) gives a second, fully independent Fn. Everything here is stored in the board's flash: no firmware patch, no background software.",
            )
            .small()
            .color(Color32::GRAY),
        );
        ui.add_space(8.0);

        if self.hid.is_none() {
            ui.label("Connect the keyboard to read the free layers.");
            return;
        }

        // ---------------- existing bindings ----------------
        ui.heading(RichText::new("Keys holding a layer").size(16.0));
        let bound = self.custom_bindings();
        if bound.is_empty() {
            ui.label("None yet — nothing on this profile maps a key to a custom layer.");
        } else {
            egui::Grid::new("custom_bindings")
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    ui.label(RichText::new("Trigger").strong());
                    ui.label(RichText::new("Holds").strong());
                    ui.label(RichText::new("Tap").strong());
                    ui.label(RichText::new("MT slot").strong());
                    ui.label("");
                    ui.end_row();
                    for binding in &bound {
                        ui.label(self.index_label(binding.trigger_index));
                        ui.label(CUSTOM_LAYER_NAMES[binding.custom_slot() as usize]);
                        ui.label(
                            name_record(binding.tap).unwrap_or_else(|| "?".into()),
                        );
                        ui.label(format!("{}", binding.slot));
                        if ui.button("Unbind").clicked() {
                            match self.stage_unbind(binding.trigger_index) {
                                Ok(()) => {}
                                Err(error) => self.status = error,
                            }
                        }
                        ui.end_row();
                    }
                });
        }
        ui.add_space(10.0);

        // ---------------- bind a new trigger ----------------
        ui.heading(RichText::new("Bind a key").size(16.0));
        ui.label(
            RichText::new(
                "Pick a physical key and the custom layer it should hold while pressed. Tapping the key keeps its normal output; holding it switches the rest of the keyboard.",
            )
            .small()
            .color(Color32::GRAY),
        );
        let mut do_bind = false;
        ui.horizontal(|ui| {
            ui.label("Key");
            egui::ComboBox::from_id_salt("bind_trigger")
                .selected_text(
                    self.bind_trigger
                        .map(|position| {
                            ROWS.iter()
                                .flat_map(|row| row.iter())
                                .find(|key| key.position == position)
                                .map(|key| key.label.to_string())
                                .unwrap_or_else(|| format!("key {position}"))
                        })
                        .unwrap_or_else(|| "— select —".into()),
                )
                .show_ui(ui, |ui| {
                    for row in ROWS {
                        for key in *row {
                            if self.index_at(key.position).is_none() {
                                continue;
                            }
                            ui.selectable_value(
                                &mut self.bind_trigger,
                                Some(key.position),
                                key.label,
                            );
                        }
                    }
                });
            ui.separator();
            ui.label("Holds");
            egui::ComboBox::from_id_salt("bind_layer")
                .selected_text(CUSTOM_LAYER_NAMES[self.bind_layer_slot as usize])
                .show_ui(ui, |ui| {
                    for (slot, name) in CUSTOM_LAYER_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.bind_layer_slot, slot as u8, *name);
                    }
                });
            ui.separator();
            ui.label("Hold delay");
            ui.add(
                egui::DragValue::new(&mut self.bind_delay_ms)
                    .range(50..=2550)
                    .suffix(" ms"),
            );
            ui.separator();
            do_bind = ui.button("Stage bind").clicked();
        });
        if do_bind {
            match self.bind_trigger {
                Some(position) => {
                    let slot = self.bind_layer_slot;
                    if let Err(error) = self.stage_bind(position, slot) {
                        self.status = format!("Bind failed: {error}");
                    }
                }
                None => self.status = "Select a key to bind first.".into(),
            }
        }
        ui.add_space(10.0);

        // ---------------- layer contents ----------------
        ui.heading(RichText::new("Layer contents").size(16.0));
        ui.label(
            RichText::new(
                "A custom layer starts as a copy of your base layer, so keys you don't redefine keep working. Seed one, then edit it on the Keys tab with the Custom A–D layer buttons.",
            )
            .small()
            .color(Color32::GRAY),
        );
        ui.add_space(4.0);
        egui::Grid::new("custom_layers")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                ui.label(RichText::new("Layer").strong());
                ui.label(RichText::new("Keymap area").strong());
                ui.label(RichText::new("Differs from base").strong());
                ui.label("");
                ui.end_row();
                for (slot, name) in CUSTOM_LAYER_NAMES.iter().enumerate() {
                    let slot = slot as u8;
                    let overrides = self.custom_overrides(slot).len();
                    ui.label(*name);
                    ui.label(format!("{}", crate::layers::custom_layer_index(slot)));
                    ui.label(if overrides == 0 {
                        "none".to_string()
                    } else {
                        format!("{overrides} key(s)")
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Seed from base").clicked()
                            && let Err(error) = self.stage_seed(slot)
                        {
                            self.status = format!("Seed failed: {error}");
                        }
                        if ui.button("Edit").clicked() {
                            self.layer_id = crate::layers::CUSTOM_LAYERS[slot as usize];
                            self.selected_key = None;
                            self.selected_index = None;
                            self.tab = Tab::Keys;
                        }
                    });
                    ui.end_row();
                }
            });
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Seeding rewrites the physical Fn key inside that layer to point at the stock Fn layer (5), so Fn+key still works while the custom layer is held. Changes are staged — press Apply to write them.",
            )
            .small()
            .color(Color32::GRAY),
        );
    }

    // ---------- Verify (live key output) ----------

    fn verify_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Verify key output");
        ui.label(
            RichText::new(
                "A global low-level keyboard hook. This is the only way to prove a layer mapping fires — and the scan code is what proves it happened inside the keyboard: a real Numpad 7 arrives as `scan=0x47`, while a software remapper leaves the physical key's `scan=0x02` in the stream.",
            )
            .small()
            .color(Color32::GRAY),
        );
        ui.add_space(8.0);

        let running = self.capture.as_ref().is_some_and(Capture::is_running);
        ui.horizontal(|ui| {
            if running {
                if ui.button("Stop capture").clicked() {
                    if let Some(capture) = self.capture.take() {
                        capture.stop();
                    }
                    self.status = "Key capture stopped.".into();
                }
                if ui.button("Clear log").clicked() {
                    if let Some(capture) = self.capture.as_ref() {
                        capture.clear();
                    }
                    self.capture_log.clear();
                }
                ui.label(
                    RichText::new("● capturing")
                        .color(Color32::from_rgb(0x66, 0xbb, 0x6a)),
                );
            } else if ui.button("Start capture").clicked() {
                let capture = Capture::start();
                if capture.is_running() {
                    self.capture_log.clear();
                    self.capture = Some(capture);
                    self.status = "Key capture started — press keys, anywhere.".into();
                } else {
                    self.status = "Could not install the keyboard hook.".into();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("{} event(s)", self.capture_log.len()));
            });
        });
        ui.add_space(6.0);

        ui.label(
            RichText::new(
                "Test recipe: press `1` (scan 0x02), then hold your custom trigger and press `1`. If the second one shows `scan=0x47` the mapping is in the board's firmware, not in software.",
            )
            .small()
            .color(Color32::GRAY),
        );
        ui.add_space(6.0);

        egui::Frame::new()
            .fill(Color32::from_rgb(0x0e, 0x11, 0x14))
            .inner_margin(8.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.capture_log.is_empty() {
                            ui.label(
                                RichText::new("no events yet")
                                    .monospace()
                                    .color(Color32::DARK_GRAY),
                            );
                        }
                        for event in &self.capture_log {
                            let note = crate::key_capture::scan_note(event.scan);
                            let colour = if note.contains("impossible to fake") {
                                Color32::from_rgb(0x8e, 0xd0, 0x8e)
                            } else if note.contains("synthetic") {
                                Color32::from_rgb(0x7a, 0x7a, 0x8a)
                            } else if note.contains("remapper") {
                                Color32::from_rgb(0xd0, 0xa0, 0x4a)
                            } else {
                                Color32::from_rgb(0xc8, 0xc8, 0xc8)
                            };
                            ui.label(RichText::new(event.render()).monospace().color(colour));
                            if !note.is_empty() {
                                ui.label(
                                    RichText::new(format!("           ↳ {note}"))
                                        .small()
                                        .color(Color32::DARK_GRAY),
                                );
                            }
                        }
                    });
            });
    }

    // ---------- Macros ----------

    fn macros_tab(&mut self, ui: &mut egui::Ui) {
        use crate::macros::{MACRO_SLOT_COUNT, MacroAction, MacroKind};

        ui.heading("Onboard macros");
        ui.label(
            RichText::new(
                "16 slots per profile, stored on the keyboard. A delay belongs to the event above it. Apply writes the whole macro area and reads it back.",
            )
            .small()
            .color(Color32::GRAY),
        );
        ui.add_space(6.0);
        if self.macros.is_none() {
            ui.label("No macro data — connect the keyboard and press Reload.");
            return;
        }

        ui.horizontal(|ui| {
            ui.label("Slot");
            egui::ComboBox::from_id_salt("macro_slot")
                .selected_text(format!("{}", self.macro_slot + 1))
                .show_ui(ui, |ui| {
                    for slot in 0..MACRO_SLOT_COUNT {
                        ui.selectable_value(&mut self.macro_slot, slot, format!("{}", slot + 1));
                    }
                });
            if let Some(index) = self.selected_index {
                ui.separator();
                ui.label(format!("Selected key record: {index}"));
            }
        });
        ui.add_space(4.0);

        let slot_index = self.macro_slot;
        let mut bind_plain = false;
        let mut bind_hold = false;
        let mut clear = false;
        {
            let slots = self.macros.as_mut().unwrap();
            let slot = &mut slots[slot_index];

            egui::Grid::new("macro_header")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut slot.name);
                    ui.end_row();
                    ui.label("Playback");
                    egui::ComboBox::from_id_salt("macro_kind")
                        .selected_text(slot.kind.label())
                        .show_ui(ui, |ui| {
                            for kind in [MacroKind::OneShot, MacroKind::HoldLoop, MacroKind::Toggle]
                            {
                                ui.selectable_value(&mut slot.kind, kind, kind.label());
                            }
                        });
                    ui.end_row();
                });
            ui.label(
                RichText::new("Repeat/toggle is for a directly bound macro key; as a hold/tap action use Play once.")
                    .small()
                    .color(Color32::GRAY),
            );

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Steps");
                if ui.button("+ Key").clicked() {
                    slot.actions.push(MacroAction::Key {
                        usage: 4,
                        modifiers: 0,
                        down: true,
                    });
                }
                if ui.button("+ Modifier").clicked() {
                    slot.actions.push(MacroAction::Modifier {
                        usage: 224,
                        down: true,
                    });
                }
                if ui.button("+ Mouse").clicked() {
                    slot.actions.push(MacroAction::Mouse {
                        button: 1,
                        down: true,
                    });
                }
                if ui.button("+ Delay").clicked() {
                    slot.actions.push(MacroAction::Delay(50));
                }
                if ui.button("Clear").clicked() {
                    clear = true;
                }
            });

            let mut remove: Option<usize> = None;
            let mut swap: Option<(usize, usize)> = None;
            let action_count = slot.actions.len();
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for (i, action) in slot.actions.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{i:02}"));
                            match action {
                                MacroAction::Key { usage, down, .. } => {
                                    egui::ComboBox::from_id_salt(("mk_dir", i))
                                        .selected_text(if *down { "press" } else { "release" })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(down, true, "press");
                                            ui.selectable_value(down, false, "release");
                                        });
                                    key_usage_picker(ui, ("mk_usage", i), usage);
                                }
                                MacroAction::Modifier { usage, down } => {
                                    egui::ComboBox::from_id_salt(("mm_dir", i))
                                        .selected_text(if *down { "press" } else { "release" })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(down, true, "press");
                                            ui.selectable_value(down, false, "release");
                                        });
                                    egui::ComboBox::from_id_salt(("mm_mod", i))
                                        .selected_text(modifier_name(*usage))
                                        .show_ui(ui, |ui| {
                                            for u in 224..=231u8 {
                                                ui.selectable_value(usage, u, modifier_name(u));
                                            }
                                        });
                                }
                                MacroAction::Mouse { button, down } => {
                                    egui::ComboBox::from_id_salt(("mb_dir", i))
                                        .selected_text(if *down { "press" } else { "release" })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(down, true, "press");
                                            ui.selectable_value(down, false, "release");
                                        });
                                    ui.add(
                                        egui::DragValue::new(button)
                                            .range(1..=16)
                                            .prefix("button "),
                                    );
                                }
                                MacroAction::Delay(ms) => {
                                    ui.label("wait");
                                    ui.add(egui::DragValue::new(ms).range(5..=65535).suffix(" ms"));
                                }
                            }
                            if i > 0 && ui.small_button("↑").clicked() {
                                swap = Some((i, i - 1));
                            }
                            if i + 1 < action_count && ui.small_button("↓").clicked() {
                                swap = Some((i, i + 1));
                            }
                            if ui.small_button("✕").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                });
            if let Some(i) = remove {
                slot.actions.remove(i);
            }
            if let Some((a, b)) = swap {
                slot.actions.swap(a, b);
            }
            if clear {
                slot.actions.clear();
            }
            ui.label(
                RichText::new(format!(
                    "{} step(s) → {} bytes on the board",
                    slot.actions.len(),
                    crate::macros::encode_actions(&slot.actions).len()
                ))
                .small()
                .color(Color32::GRAY),
            );

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Save macro").clicked() {
                    self.save_macro_slot(slot_index, false);
                }
                if ui.button("Save + bind to selected key").clicked() {
                    self.save_macro_slot(slot_index, true);
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Bind macro to selected key").clicked() {
                    bind_plain = true;
                }
                if ui.button("Use as hold/tap HOLD action").clicked() {
                    bind_hold = true;
                }
            });
            ui.label(
                RichText::new("Tap = the key's normal function, hold = this macro. Set the tap key and delay on the Advanced tab.")
                    .small()
                    .color(Color32::GRAY),
            );
        }

        if bind_plain {
            if let Some(index) = self.selected_index {
                let kind = self.macros.as_ref().unwrap()[slot_index].kind;
                if let Some(layer) = self.layers.get_mut(self.layer_id) {
                    layer.set_record(
                        index,
                        [crate::macros::KEY_TYPE_MACRO, slot_index as u8, kind as u8],
                    );
                }
                self.status = format!(
                    "Record {index} now plays macro {} ({}). Apply to write.",
                    slot_index + 1,
                    self.macros.as_ref().unwrap()[slot_index].kind.label()
                );
            } else {
                self.status = "Pick a key on the Keys tab first.".into();
            }
        }
        if bind_hold {
            if let Some(index) = self.selected_index {
                self.bind_macro_to_mt(index, slot_index);
            } else {
                self.status = "Pick a key on the Keys tab first.".into();
            }
        }

        ui.separator();
        ui.collapsing("Type text as a macro", |ui| {
            ui.label("US-layout letters, digits, space, enter, . , - / ; ' = [ ] \\ `");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.macro_name_buf);
                if ui.button("Replace steps with this text").clicked() {
                    let text = self.macro_name_buf.clone();
                    let actions = text_to_actions(&text);
                    if actions.is_empty() {
                        self.status = "Nothing typable in that text.".into();
                    } else {
                        self.macros.as_mut().unwrap()[slot_index].actions = actions;
                        self.status = format!("Macro {} now types the text.", slot_index + 1);
                    }
                }
            });
        });
    }

    /// Save a macro slot through the same verified Apply path as the top bar.
    /// Optionally bind it first, because the firmware only commits a macro body
    /// once the slot is referenced by a key.
    fn save_macro_slot(&mut self, slot_index: usize, bind: bool) {
        if bind {
            let Some(index) = self.selected_index else {
                self.status =
                    "Pick a key on the Keys tab first, or use Save macro without binding.".into();
                return;
            };
            let kind = self
                .macros
                .as_ref()
                .map(|slots| slots[slot_index].kind)
                .unwrap_or_default();
            if let Some(layer) = self.layers.get_mut(self.layer_id) {
                layer.set_record(
                    index,
                    [crate::macros::KEY_TYPE_MACRO, slot_index as u8, kind as u8],
                );
            }
        }
        if self.macros_dirty() || self.layers.any_dirty() || self.advanced_dirty() {
            self.apply_all();
        } else {
            self.status = "Nothing changed to save.".into();
        }
    }

    /// Put `[0x21, macro, kind]` into an MT slot's hold action and point the
    /// selected key at that slot. The tap action and delay are left as they
    /// are (edit them on the Advanced tab).
    fn bind_macro_to_mt(&mut self, index: usize, macro_slot: usize) {
        let Some(mt) = self.mt.as_mut() else {
            self.status = "No MT data loaded.".into();
            return;
        };
        let current = self
            .layers
            .get(self.layer_id)
            .and_then(|layer| layer.record(index));
        let slot_idx = match current {
            Some([0x92, slot, _]) => slot as usize,
            _ => (0..crate::advanced::MT_SLOT_COUNT)
                .find(|slot| {
                    let at = slot * 6;
                    mt[at..at + 6].iter().all(|b| *b == 0)
                })
                .unwrap_or(1),
        };
        let offset = slot_idx * 6;
        let mut slot = crate::advanced::MtSlot::decode(&mt[offset..offset + 6]).unwrap_or(
            crate::advanced::MtSlot {
                click: KeyRecord {
                    key_type: 0x10,
                    code1: 0,
                    code2: 0x39,
                },
                down: KeyRecord {
                    key_type: 0x32,
                    code1: 1,
                    code2: 0,
                },
                delay_ms: 150,
            },
        );
        // Keep the existing tap action; if it is empty, fall back to the key's
        // physical default so a hold/tap binding never loses the plain key.
        if slot.click.key_type == 0 || slot.click.key_type == 0xff {
            let usage = current.map(|rec| rec[2]).unwrap_or(0x39);
            slot.click = KeyRecord {
                key_type: 0x10,
                code1: 0,
                code2: usage,
            };
        }
        slot.down = crate::macros::macro_record(macro_slot, crate::macros::MacroKind::OneShot);
        mt[offset..offset + 6].copy_from_slice(&slot.encode());
        if let Some(layer) = self.layers.get_mut(self.layer_id) {
            layer.set_record(index, [0x92, slot_idx as u8, (slot.delay_ms / 10) as u8]);
        }
        self.status = format!(
            "Record {index}: tap = {}, hold = macro {} (MT slot {slot_idx}). Apply to write.",
            name_record(slot.click.to_bytes()).unwrap_or_else(|| "key".into()),
            macro_slot + 1
        );
    }
}

/// Label for a HID modifier usage (224..=231).
fn modifier_name(usage: u8) -> &'static str {
    [
        "LCtrl", "LShift", "LAlt", "LWin", "RCtrl", "RShift", "RAlt", "RWin",
    ]
    .get(usage.wrapping_sub(224) as usize)
    .copied()
    .unwrap_or("Mod")
}

/// Searchable dropdown of every keyboard-page usage the macro editor offers.
fn key_usage_picker(ui: &mut egui::Ui, id: impl std::hash::Hash, usage: &mut u8) {
    let current = keycodes::label_for(KeyRecord::basic(*usage, 0))
        .map(str::to_string)
        .unwrap_or_else(|| format!("0x{usage:02x}"));
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .width(140.0)
        .show_ui(ui, |ui| {
            for (group, keys) in keycodes::GROUPS {
                if group == &"System" {
                    continue;
                }
                for key in keys.iter() {
                    let record = key.record;
                    if record.key_type != keycodes::WIRE_KEYBOARD || record.code1 != 0 {
                        continue;
                    }
                    ui.selectable_value(usage, record.code2, format!("{group}: {}", key.label));
                }
            }
        });
}

/// Expand text into press/release macro steps, adding Shift where the US
/// layout needs it. Returns an empty list when nothing is typable.
fn text_to_actions(text: &str) -> Vec<crate::macros::MacroAction> {
    use crate::macros::MacroAction;
    let mut out = Vec::new();
    for ch in text.chars() {
        let Some((usage, shift)) = char_to_usage(ch) else {
            continue;
        };
        if shift {
            out.push(MacroAction::Modifier {
                usage: 225,
                down: true,
            });
        }
        out.push(MacroAction::Key {
            usage,
            modifiers: 0,
            down: true,
        });
        out.push(MacroAction::Key {
            usage,
            modifiers: 0,
            down: false,
        });
        if shift {
            out.push(MacroAction::Modifier {
                usage: 225,
                down: false,
            });
        }
    }
    out
}

/// US-layout character → (HID usage, needs shift).
fn char_to_usage(ch: char) -> Option<(u8, bool)> {
    let pair = match ch {
        'a'..='z' => (ch as u8 - b'a' + 4, false),
        'A'..='Z' => (ch as u8 - b'A' + 4, true),
        '1'..='9' => (ch as u8 - b'1' + 30, false),
        '0' => (39, false),
        '!' => (30, true),
        '@' => (31, true),
        '#' => (32, true),
        '$' => (33, true),
        '%' => (34, true),
        '^' => (35, true),
        '&' => (36, true),
        '*' => (37, true),
        '(' => (38, true),
        ')' => (39, true),
        ' ' => (44, false),
        '\n' | '\r' => (40, false),
        '\t' => (43, false),
        '-' => (45, false),
        '_' => (45, true),
        '=' => (46, false),
        '+' => (46, true),
        '[' => (47, false),
        '{' => (47, true),
        ']' => (48, false),
        '}' => (48, true),
        '\\' => (49, false),
        '|' => (49, true),
        ';' => (51, false),
        ':' => (51, true),
        '\'' => (52, false),
        '"' => (52, true),
        '`' => (53, false),
        '~' => (53, true),
        ',' => (54, false),
        '<' => (54, true),
        '.' => (55, false),
        '>' => (55, true),
        '/' => (56, false),
        '?' => (56, true),
        _ => return None,
    };
    Some(pair)
}

/// Minimal editor for a 3-byte key record: type dropdown + two hex bytes.
fn record_editor(ui: &mut egui::Ui, record: &mut KeyRecord) {
    egui::ComboBox::from_id_salt(("rectype", record.code1, record.code2))
        .selected_text(format!("0x{:02x}", record.key_type))
        .show_ui(ui, |ui| {
            for (id, name) in [
                (0x10u8, "Keyboard"),
                (0x30, "Media"),
                (
                    0x21,
                    "Macro (c1 = slot 1-16, c2 = 0 once / 1 held / 2 toggle)",
                ),
                (0x32, "Fn"),
                (0xf0, "Vendor"),
                (0xff, "Empty"),
            ] {
                ui.selectable_value(&mut record.key_type, id, format!("{name} (0x{id:02x})"));
            }
        });
    ui.add(
        egui::DragValue::new(&mut record.code1)
            .range(0..=255)
            .prefix("c1 "),
    );
    ui.add(
        egui::DragValue::new(&mut record.code2)
            .range(0..=255)
            .prefix("c2 "),
    );
}

impl eframe::App for MchoseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(capture) = self.capture.as_ref() {
            let trace = std::env::var("MCHOSE_CAPTURE_TRACE").is_ok();
            let events = capture.drain();
            if !events.is_empty() {
                eprintln!("[capture] drained {} event(s)", events.len());
                self.capture_log.extend(events);
            }
            // The Verify tab is explicitly live. Without a repaint request,
            // eframe becomes idle and stops calling update() before the hook's
            // event queue can be drained, leaving a running capture with a
            // permanently empty log.
            if capture.is_running() && self.tab == Tab::Verify {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
            if trace {
                // A one-line heartbeat makes "the hook is silent" and "the UI
                // is not polling" distinguishable without a debugger.
                static TICKS: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0);
                let tick = TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if tick % 90 == 0 {
                    eprintln!(
                        "[capture] hits={} log={} running={}",
                        capture.callback_hits(),
                        self.capture_log.len(),
                        capture.is_running()
                    );
                }
            }
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(8.0);
            self.top_bar(ui);
            ui.add_space(8.0);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let keys = self.layers.modified_count();
                    let config_dirty = self.func_dirty()
                        || self.travel_dirty()
                        || self.advanced_dirty()
                        || self.macros_dirty();
                    let label = match (keys, config_dirty) {
                        (0, false) => "Clean".to_string(),
                        (keys, false) => format!("{keys} key change(s)"),
                        (keys, true) => format!("{keys} key change(s) + config"),
                    };
                    ui.label(RichText::new(label).small());
                });
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL_BG).inner_margin(12.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Keys => self.keyboard_view(ui),
                    Tab::CustomFn => self.custom_fn_tab(ui),
                    Tab::Lighting => self.lighting_tab(ui),
                    Tab::Performance => self.performance_tab(ui),
                    Tab::Switches => self.switches_tab(ui),
                    Tab::Advanced => self.advanced_tab(ui),
                    Tab::Macros => self.macros_tab(ui),
                    Tab::Verify => self.verify_tab(ui),
                });
            });
        self.picker(ctx);
    }
}

/// The record the firmware ships for a physical position, derived from the
/// model table: modulate keys use the modifier bitmask form, everything else a
/// plain keyboard record.
fn default_record(position: u8) -> Option<[u8; 3]> {
    let key = crate::models::ace68_v2::by_position(position)?;
    let usage = key.hid_usage;
    Some(if (0xe0..=0xe7).contains(&usage) {
        [0x10, 1u8 << (usage - 0xe0), 0x00]
    } else if usage < 0x100 {
        [0x10, 0x00, usage as u8]
    } else {
        return None;
    })
}

/// Name a firmware key record using the vendor catalogue, falling back to a
/// readable form of the raw encoding for anything not in the picker.
fn name_record(record: [u8; 3]) -> Option<String> {
    let key = KeyRecord {
        key_type: record[0],
        code1: record[1],
        code2: record[2],
    };
    if let Some(label) = keycodes::label_for(key) {
        return Some(label.to_string());
    }
    // Common media records in this firmware are Consumer-page values stored
    // little-endian. These are the labels the board's own Fn layer ships with.
    if record[0] == 0x30 {
        let usage = u16::from_le_bytes([record[1], record[2]]);
        let label = match usage {
            0x00b5 => "Next Track",
            0x00b6 => "Prev Track",
            0x00b7 => "Stop",
            0x00cd => "Play/Pause",
            0x00e2 => "Mute",
            0x00e9 => "Volume +",
            0x00ea => "Volume -",
            _ => return Some(format!("Consumer 0x{usage:04x}")),
        };
        return Some(label.into());
    }
    // Advanced-key records for this firmware family.
    match record[0] {
        0x90 => return Some(format!("DKS slot {}", record[1])),
        0x91 => return Some(format!("TGL slot {}", record[1])),
        0x92 => {
            return Some(format!(
                "MT slot {} ({} ms)",
                record[1],
                record[2] as u16 * 10
            ));
        }
        0x93 => return Some("RS".into()),
        0x94 => return Some(format!("SOCD ↔ {}", record[2])),
        0x95 => return Some("LT".into()),
        0x21 => {
            let kind = crate::macros::MacroKind::from_u8(record[2]).label();
            return Some(format!("Macro {} ({kind})", record[1] + 1));
        }
        _ => {}
    }
    if record[0] == 0x32 {
        let label = match record[1] {
            0x00 => "Fn0",
            0x01 => "Fn",
            0x02 => "Mac Fn",
            0x03 => "Fn3",
            _ => return Some(format!("Fn{}", record[1])),
        };
        return Some(label.into());
    }
    // Vendor function IDs recovered from the board's own default Fn layer.
    // Several ids are per-key "no Fn function" sentinels (the vendor layout has
    // no second code for those keys) — show them as a dash, not an invented name.
    if record[0] == 0xf0 {
        let label = match record[1] {
            0x02 => "Lock Win",
            0x04 => "Win Layer",
            0x05 => "Mac Layer",
            0xff => "Disabled",
            // Per-key "nothing bound on this Fn layer" markers.
            0x08 | 0x2f | 0x32 | 0x33 | 0x35 | 0x36 | 0x37 | 0x3e => "—",
            _ => return Some(format!("Function 0x{:02x}", record[1])),
        };
        return Some(label.into());
    }
    // Modifier-only records are `[0x10, bitmask, 0x00]`; a bitmask only ever
    // sets bits 0-3, so anything above 0x0f is a vendor subcommand instead.
    if record[0] == 0x10 && record[2] == 0 && record[1] > 0x0f {
        let label = match record[1] {
            0x10 => "Ctrl (both)",
            0x11 => "Shift (both)",
            _ => return Some(format!("Function 0x{:02x}", record[1])),
        };
        return Some(label.into());
    }
    let fallback = match record[0] {
        0x10 => {
            let modifiers = crate::profile::modifier_prefix(record[1]);
            match record[2] {
                0 => format!("{modifiers}mod 0x{:02x}", record[1]),
                usage => {
                    let base = format!("0x{usage:02x}");
                    if modifiers.is_empty() {
                        base
                    } else {
                        format!("{modifiers}{base}")
                    }
                }
            }
        }
        0xff => "Empty".to_string(),
        0xf3 => "Disabled".to_string(),
        other => format!("type 0x{other:02x}"),
    };
    Some(fallback)
}

fn effect_name(id: u8) -> String {
    LIGHTING_EFFECTS
        .iter()
        .find(|(value, _)| *value == id)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| format!("Effect {id}"))
}

fn rate_name(id: u8) -> String {
    [
        "1000 Hz", "500 Hz", "250 Hz", "125 Hz", "8000 Hz", "4000 Hz", "2000 Hz",
    ]
    .get(id as usize)
    .map(|name| (*name).to_string())
    .unwrap_or_else(|| format!("Mode {id}"))
}

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MCHOSE — Ace 68 V2-III")
            .with_inner_size([1060.0, 580.0])
            .with_min_inner_size([820.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MCHOSE",
        options,
        Box::new(|_cc| Ok(Box::new(MchoseApp::new()))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::LAYERS_PER_PROFILE;

    #[test]
    fn the_lighting_table_covers_every_id_the_board_accepted() {
        assert_eq!(LIGHTING_EFFECTS.len(), 24);
        assert_eq!(LIGHTING_EFFECTS[0], (0, "Off"));
        assert_eq!(LIGHTING_EFFECTS.last().copied(), Some((23, "Sword Array")));
    }

    #[test]
    fn layer_ids_cover_all_twelve_areas() {
        let mut seen = std::collections::HashSet::new();
        for profile in 0..PROFILE_COUNT {
            for os in 0..2u8 {
                for kind in 0..2u8 {
                    assert!(seen.insert(LayerId::new(profile, os, kind).index()));
                }
            }
        }
        assert_eq!(seen.len(), (PROFILE_COUNT * LAYERS_PER_PROFILE) as usize);
    }

    #[test]
    fn the_layout_covers_most_addressable_keys() {
        let mut in_layout = std::collections::HashSet::new();
        for row in ROWS {
            for key in *row {
                if let Some(index) = crate::models::ace68_v2::key_index(key.position) {
                    in_layout.insert(index);
                }
            }
        }
        assert!(
            in_layout.len() >= 60,
            "layout covers only {}",
            in_layout.len()
        );
    }

    #[test]
    fn effect_and_rate_names_fall_back_instead_of_panicking() {
        assert_eq!(effect_name(13), "Ripple Dance");
        assert!(effect_name(200).starts_with("Effect"));
        assert_eq!(rate_name(0), "1000 Hz");
        assert!(rate_name(200).starts_with("Mode"));
    }
}
