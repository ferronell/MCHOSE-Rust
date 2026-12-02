//! Native MCHOSE configurator UI (egui/eframe).
//!
//! Runs against the emulator by default so the whole remap → validate →
//! apply → read-back loop is testable without hardware. A physical device is
//! used only when explicitly enabled.

use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};

use crate::keyboard::{KeyboardClient, KeyboardCodec};
use crate::models;
use crate::profile::{KeyBinding, Profile};
use crate::transport::{Emulator, Transport};
use crate::ui_keys::ASSIGNABLE;
use crate::ui_layout::ROWS;

const ACCENT: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);
const KEY_BG: Color32 = Color32::from_rgb(0x1f, 0x24, 0x2b);
const KEY_SELECTED: Color32 = Color32::from_rgb(0x2b, 0x4c, 0x7e);
const KEY_REMAPPED: Color32 = Color32::from_rgb(0x2a, 0x3d, 0x2f);
const PANEL_BG: Color32 = Color32::from_rgb(0x14, 0x17, 0x1b);

enum Backend {
    Emulator(Emulator),
    #[allow(dead_code)]
    Physical,
}

impl Backend {
    fn client(self) -> KeyboardClient<impl Transport> {
        match self {
            Backend::Emulator(emulator) => KeyboardClient::new(emulator, KeyboardCodec::new(0)),
            Backend::Physical => unreachable!(),
        }
    }
}

pub struct MchoseApp {
    profile: Profile,
    selected: Option<u8>,
    status: String,
    dirty: bool,
    show_picker: bool,
    last_path: Option<PathBuf>,
}

impl Default for MchoseApp {
    fn default() -> Self {
        Self {
            profile: Profile::new("Default"),
            selected: None,
            status: "Emulator ready — select a key to remap it.".into(),
            dirty: false,
            show_picker: false,
            last_path: None,
        }
    }
}

impl MchoseApp {
    fn binding_for(&self, position: u8) -> KeyBinding {
        self.profile.key(position).copied().unwrap_or_else(|| {
            models::ace68_v2::by_position(position)
                .map(|key| KeyBinding::from_usage(key.hid_usage))
                .unwrap_or(KeyBinding::from_usage(0))
        })
    }

    fn apply_to_device(&mut self) {
        if let Err(error) = self.profile.validate() {
            self.status = format!("Validation failed: {error}");
            return;
        }
        let records = self.profile.to_records();
        let mut client = Backend::Emulator(Emulator::new(0)).client();
        match client.write_keymap(0, 0, &records) {
            Ok(()) => {
                // Read back to confirm.
                let positions: Vec<u16> = records.iter().map(|(p, _)| *p).collect();
                match client.read_keymap(0, 0, &positions) {
                    Ok(readback) if readback == records => {
                        self.status =
                            format!("Applied {} remaps (read-back verified).", records.len());
                        self.dirty = false;
                    }
                    Ok(readback) => {
                        self.status = format!("Read-back mismatch: {readback:?}");
                    }
                    Err(error) => self.status = format!("Read-back failed: {error}"),
                }
            }
            Err(error) => self.status = format!("Write failed: {error}"),
        }
    }

    fn save_profile(&mut self) {
        let path = self
            .last_path
            .clone()
            .unwrap_or_else(|| PathBuf::from(format!("{}.json", self.profile.name())));
        match self.profile.to_json() {
            Ok(json) => match std::fs::write(&path, json) {
                Ok(()) => {
                    self.status = format!("Saved to {}", path.display());
                    self.last_path = Some(path);
                    self.dirty = false;
                }
                Err(error) => self.status = format!("Save failed: {error}"),
            },
            Err(error) => self.status = format!("Save failed: {error}"),
        }
    }

    fn load_profile(&mut self) {
        let Some(path) = self.last_path.clone() else {
            self.status = "No profile path set yet — save once first.".into();
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(json) => match Profile::from_json(&json) {
                Ok(profile) => {
                    self.profile = profile;
                    self.status = format!("Loaded {}", path.display());
                    self.dirty = false;
                }
                Err(error) => self.status = format!("Load failed: {error}"),
            },
            Err(error) => self.status = format!("Load failed: {error}"),
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("MCHOSE").strong());
            ui.label(RichText::new("Ace 68 V2").color(Color32::GRAY));
            ui.separator();
            ui.label(RichText::new("Emulator").color(Color32::from_rgb(0x66, 0xbb, 0x6a)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Load").clicked() {
                    self.load_profile();
                }
                if ui.button("Save").clicked() {
                    self.save_profile();
                }
                let apply = egui::Button::new(
                    RichText::new(if self.dirty { "Apply *" } else { "Apply" })
                        .color(Color32::WHITE),
                )
                .fill(if self.dirty {
                    ACCENT
                } else {
                    Color32::DARK_GRAY
                });
                if ui.add(apply).clicked() {
                    self.apply_to_device();
                }
            });
        });
    }

    fn keyboard_view(&mut self, ui: &mut egui::Ui) {
        let unit = (ui.available_width() / 16.0).clamp(28.0, 56.0);
        let key_size = Vec2::new(unit - 4.0, unit - 4.0);
        for row in ROWS {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for key in *row {
                    let is_selected = self.selected == Some(key.position);
                    let is_remapped = self.profile.key(key.position).is_some();
                    let fill = if is_selected {
                        KEY_SELECTED
                    } else if is_remapped {
                        KEY_REMAPPED
                    } else {
                        KEY_BG
                    };
                    let binding = self.binding_for(key.position);
                    let label = if is_remapped {
                        format!("{}\n→{}", key.label, describe_binding(binding))
                    } else {
                        key.label.to_string()
                    };
                    let button = egui::Button::new(
                        RichText::new(label)
                            .size(if unit > 40.0 { 12.0 } else { 10.0 })
                            .color(Color32::from_rgb(0xe8, 0xe8, 0xe8)),
                    )
                    .fill(fill)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x35, 0x3b, 0x44)))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(key.width * unit - 4.0, key_size.y));
                    if ui.add(button).clicked() {
                        self.selected = Some(key.position);
                        self.show_picker = true;
                    }
                }
            });
        }
    }

    fn picker(&mut self, ctx: &egui::Context) {
        if !self.show_picker {
            return;
        }
        let Some(position) = self.selected else {
            return;
        };
        let mut close = false;
        egui::Window::new(format!("Assign to position {position}"))
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label("Pick a new function for this key:");
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        for (group, keys) in ASSIGNABLE {
                            ui.collapsing(*group, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for assign in *keys {
                                        if ui.button(assign.label).clicked() {
                                            self.profile.set_key(position, assign.binding);
                                            self.dirty = true;
                                            self.status = format!(
                                                "Position {position} → {}",
                                                describe_binding(assign.binding)
                                            );
                                            close = true;
                                        }
                                    }
                                });
                            });
                        }
                    });
                ui.separator();
                if ui.button("Restore default").clicked() {
                    self.profile.clear_key(position);
                    self.dirty = true;
                    close = true;
                }
            });
        if close {
            self.show_picker = false;
        }
    }
}

fn describe_binding(binding: KeyBinding) -> String {
    let mods = [
        (0b0001, "Ctrl"),
        (0b0010, "Shift"),
        (0b0100, "Alt"),
        (0b1000, "Win"),
    ];
    let prefix: Vec<&str> = mods
        .iter()
        .filter(|(bit, _)| binding.modifiers & bit != 0)
        .map(|(_, name)| *name)
        .collect();
    let base = ASSIGNABLE
        .iter()
        .flat_map(|(_, keys)| *keys)
        .find(|a| a.binding.usage == binding.usage)
        .map(|a| a.label.to_string())
        .unwrap_or_else(|| format!("0x{:02x}", binding.usage));
    if prefix.is_empty() {
        base
    } else {
        format!("{}+{}", prefix.join("+"), base)
    }
}

impl eframe::App for MchoseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(8.0);
            self.top_bar(ui);
            ui.add_space(8.0);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(if self.dirty {
                            "Unsaved changes"
                        } else {
                            "Clean"
                        })
                        .small(),
                    );
                });
            });
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL_BG).inner_margin(12.0))
            .show(ctx, |ui| {
                self.keyboard_view(ui);
            });
        self.picker(ctx);
    }
}

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MCHOSE — Ace 68 V2")
            .with_inner_size([1000.0, 460.0])
            .with_min_inner_size([760.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MCHOSE",
        options,
        Box::new(|_cc| Ok(Box::<MchoseApp>::default())),
    )
}
