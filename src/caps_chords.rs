//! Independent CapsLock chords for Windows.
//!
//! This is deliberately not described as an onboard layer: the ACE68 V2-III
//! exposes only base and Fn maps per OS, and `0x95` is last-key priority, not
//! layer-tap. Independent Caps chords therefore need two halves:
//!
//! 1. Caps must stop being hold/tap (MT tap-Caps / hold-Fn). Otherwise holding
//!    Caps switches the board's Fn layer and the keyboard itself sends `F1` for
//!    `Caps+1`, which no software hook can tell apart from a real `Fn+1`.
//!    [`caps_record`] produces the plain CapsLock record that replaces it.
//! 2. A low-level keyboard hook (see `caps_hook`) swallows Caps while the app
//!    runs and emits the chord output instead.
//!
//! Fn and the firmware Fn map are never touched, so `Fn+1` stays `F1`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum ChordOutput {
    /// HID keyboard-page usage.
    Key(u8),
    /// An onboard macro slot (zero based). The hook replays the macro it caches
    /// from the board's macro area; the board stays the source of truth.
    Macro(u8),
}

impl ChordOutput {
    pub fn label(self) -> String {
        match self {
            Self::Key(usage) => {
                crate::keycodes::label_for(crate::ace68::KeyRecord::basic(usage, 0))
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("usage {usage:#04x}"))
            }
            Self::Macro(slot) => format!("Macro {}", slot + 1),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapsSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Profile index -> (physical HID usage -> what the chord sends).
    #[serde(default)]
    pub profiles: BTreeMap<u8, BTreeMap<u8, ChordOutput>>,
}

fn default_true() -> bool {
    true
}

impl Default for CapsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            profiles: BTreeMap::new(),
        }
    }
}

impl CapsSettings {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("MCHOSE-Rust").join("caps-chords.json")
    }

    pub fn load() -> Result<Self, String> {
        let path = Self::path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("write {}: {e}", path.display()))
    }

    pub fn output(&self, profile: u8, usage: u8) -> Option<ChordOutput> {
        self.profiles.get(&profile)?.get(&usage).copied()
    }

    pub fn set_output(&mut self, profile: u8, usage: u8, output: Option<ChordOutput>) {
        let map = self.profiles.entry(profile).or_default();
        match output {
            Some(output) => {
                map.insert(usage, output);
            }
            None => {
                map.remove(&usage);
                if map.is_empty() {
                    self.profiles.remove(&profile);
                }
            }
        }
    }

    pub fn bindings(&self, profile: u8) -> Vec<(u8, ChordOutput)> {
        self.profiles
            .get(&profile)
            .map(|map| map.iter().map(|(usage, out)| (*usage, *out)).collect())
            .unwrap_or_default()
    }
}

/// HID usage of CapsLock itself.
pub const CAPS_USAGE: u8 = 0x39;

/// Plain CapsLock record: what Caps must be set to for the hook to see the
/// physical key instead of the board turning it into Fn.
pub fn caps_record() -> crate::ace68::KeyRecord {
    crate::ace68::KeyRecord::basic(CAPS_USAGE, 0)
}

/// True while the board still ships CapsLock as hold/tap (`92 slot delay`).
pub fn is_stock_caps_mt(record: [u8; 3]) -> bool {
    record[0] == 0x92
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HookEvent {
    None,
    /// Emit one complete CapsLock tap (press+release) instead of the physical key.
    CapsTap,
    /// Emit this output's press/release in place of the physical key.
    Replace(ChordOutput, bool),
    /// Chords still held when Caps is released: emit their releases now, or the
    /// target key would stay latched down system-wide.
    ReleaseAll(Vec<ChordOutput>),
}

/// Arbitration between a Caps tap and a Caps chord. Independent of Win32 so the
/// edge cases are testable.
#[derive(Debug, Default)]
pub struct ChordState {
    caps_down: bool,
    chord_used: bool,
    /// Chords currently held, in press order.
    active: Vec<(u8, ChordOutput)>,
}

impl ChordState {
    pub fn caps(&mut self, down: bool, injected: bool) -> HookEvent {
        if injected {
            return HookEvent::None;
        }
        if down {
            if self.caps_down {
                return HookEvent::None;
            }
            self.caps_down = true;
            self.chord_used = false;
            self.active.clear();
            // Swallow the press; a tap is emitted atomically on release so a
            // chord never leaves a stray capital behind.
            HookEvent::None
        } else {
            if !self.caps_down {
                return HookEvent::None;
            }
            self.caps_down = false;
            let stuck: Vec<ChordOutput> = self.active.drain(..).map(|(_, out)| out).collect();
            let chord_used = std::mem::replace(&mut self.chord_used, false);
            if !stuck.is_empty() {
                HookEvent::ReleaseAll(stuck)
            } else if chord_used {
                HookEvent::None
            } else {
                HookEvent::CapsTap
            }
        }
    }

    pub fn key(
        &mut self,
        profile: u8,
        usage: u8,
        down: bool,
        injected: bool,
        settings: &CapsSettings,
    ) -> HookEvent {
        if injected || !settings.enabled || !self.caps_down || usage == CAPS_USAGE {
            return HookEvent::None;
        }
        let Some(output) = settings.output(profile, usage) else {
            return HookEvent::None;
        };
        if down {
            if self.active.iter().any(|(held, _)| *held == usage) {
                // OS auto-repeat must not retrigger a macro.
                return HookEvent::None;
            }
            self.chord_used = true;
            self.active.push((usage, output));
            HookEvent::Replace(output, true)
        } else if let Some(at) = self.active.iter().position(|(held, _)| *held == usage) {
            self.active.remove(at);
            HookEvent::Replace(output, false)
        } else {
            HookEvent::None
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> CapsSettings {
        let mut value = CapsSettings::default();
        value.set_output(1, 0x1e, Some(ChordOutput::Key(0x3a))); // Caps+1 -> F1 usage
        value
    }

    #[test]
    fn caps_tap_emits_one_atomic_toggle_on_release() {
        let mut state = ChordState::default();
        assert_eq!(state.caps(true, false), HookEvent::None);
        assert_eq!(state.caps(false, false), HookEvent::CapsTap);
        assert_eq!(state.caps(true, false), HookEvent::None);
        assert_eq!(state.caps(false, false), HookEvent::CapsTap);
    }

    #[test]
    fn chord_replaces_both_edges_and_suppresses_the_caps_tap() {
        let value = settings();
        let mut state = ChordState::default();
        state.caps(true, false);
        assert_eq!(
            state.key(1, 0x1e, true, false, &value),
            HookEvent::Replace(ChordOutput::Key(0x3a), true)
        );
        // Auto-repeat of the physical key must not retrigger.
        assert_eq!(state.key(1, 0x1e, true, false, &value), HookEvent::None);
        assert_eq!(
            state.key(1, 0x1e, false, false, &value),
            HookEvent::Replace(ChordOutput::Key(0x3a), false)
        );
        assert_eq!(state.caps(false, false), HookEvent::None);
    }

    #[test]
    fn releasing_caps_first_releases_held_chords() {
        let value = settings();
        let mut state = ChordState::default();
        state.caps(true, false);
        state.key(1, 0x1e, true, false, &value);
        assert_eq!(
            state.caps(false, false),
            HookEvent::ReleaseAll(vec![ChordOutput::Key(0x3a)])
        );
        // The late physical release must not emit a second release.
        assert_eq!(state.key(1, 0x1e, false, false, &value), HookEvent::None);
    }

    #[test]
    fn fn_and_unassigned_keys_are_untouched() {
        let value = settings();
        let mut state = ChordState::default();
        state.caps(true, false);
        assert_eq!(state.key(1, 0x1f, true, false, &value), HookEvent::None);
        assert_eq!(state.key(2, 0x1e, true, false, &value), HookEvent::None);
        assert_eq!(state.key(1, 0x1e, true, true, &value), HookEvent::None);
    }

    #[test]
    fn disabled_settings_and_plain_typing_are_transparent() {
        let mut value = settings();
        let mut state = ChordState::default();
        assert_eq!(state.key(1, 0x1e, true, false, &value), HookEvent::None);
        value.enabled = false;
        state.caps(true, false);
        assert_eq!(state.key(1, 0x1e, true, false, &value), HookEvent::None);
    }

    #[test]
    fn settings_round_trip_through_json() {
        let mut value = settings();
        value.set_output(2, 0x12, Some(ChordOutput::Macro(3)));
        let text = serde_json::to_string(&value).unwrap();
        let back: CapsSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, value);
        assert_eq!(back.output(2, 0x12), Some(ChordOutput::Macro(3)));
    }
}
