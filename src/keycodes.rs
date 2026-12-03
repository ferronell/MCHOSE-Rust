//! Assignable key functions for the ACE68 V2-III.
//!
//! Generated from the M-HUB vendor key table (`re/keytypes.json`) and mapped onto
//! the wire encoding this firmware stores, verified on hardware:
//! `0x10` keyboard page, `0x30` consumer page, `0xF0` vendor function.
//!
//! Regenerate with `python gen_keycodes.py`; do not hand-edit.

use crate::ace68::KeyRecord;

/// HID keyboard-page record type.
pub const WIRE_KEYBOARD: u8 = 0x10;
/// HID consumer-page record type.
pub const WIRE_CONSUMER: u8 = 0x30;
/// Vendor/advanced function record type (id in `code1`).
pub const WIRE_SPECIAL: u8 = 0xF0;

/// One assignable key function.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FnKey {
    pub label: &'static str,
    pub record: KeyRecord,
}

const fn k(label: &'static str, key_type: u8, code1: u8, code2: u8) -> FnKey {
    FnKey {
        label,
        record: KeyRecord {
            key_type,
            code1,
            code2,
        },
    }
}

/// Keyboard-page usage with no modifier mask.
const fn kb(label: &'static str, usage: u8) -> FnKey {
    k(label, WIRE_KEYBOARD, 0, usage)
}

/// Consumer-page usage (media, shortcuts).
const fn media(label: &'static str, usage: u16) -> FnKey {
    k(
        label,
        WIRE_CONSUMER,
        (usage & 0xff) as u8,
        (usage >> 8) as u8,
    )
}

/// Letters.
pub const LETTERS: &[FnKey] = &[
    kb("A", 4),
    kb("B", 5),
    kb("C", 6),
    kb("D", 7),
    kb("E", 8),
    kb("F", 9),
    kb("G", 10),
    kb("H", 11),
    kb("I", 12),
    kb("J", 13),
    kb("K", 14),
    kb("L", 15),
    kb("M", 16),
    kb("N", 17),
    kb("O", 18),
    kb("P", 19),
    kb("Q", 20),
    kb("R", 21),
    kb("S", 22),
    kb("T", 23),
    kb("U", 24),
    kb("V", 25),
    kb("W", 26),
    kb("X", 27),
    kb("Y", 28),
    kb("Z", 29),
];

/// Numbers.
pub const NUMBERS: &[FnKey] = &[
    kb("1", 30),
    kb("2", 31),
    kb("3", 32),
    kb("4", 33),
    kb("5", 34),
    kb("6", 35),
    kb("7", 36),
    kb("8", 37),
    kb("9", 38),
    kb("0", 39),
];

/// Punctuation.
pub const PUNCTUATION: &[FnKey] = &[
    kb("-", 45),
    kb("=", 46),
    kb("]", 48),
    kb("\\", 49),
    kb(";", 51),
    kb("'", 52),
    kb("`", 53),
    kb(",", 54),
    kb(".", 55),
    kb("/", 56),
];

/// Modifiers.
pub const MODIFIERS: &[FnKey] = &[
    k("LCtrl", WIRE_KEYBOARD, 0x01, 0x00),
    k("LShift", WIRE_KEYBOARD, 0x02, 0x00),
    k("LAlt", WIRE_KEYBOARD, 0x04, 0x00),
    k("LWin", WIRE_KEYBOARD, 0x08, 0x00),
    k("RCtrl", WIRE_KEYBOARD, 0x10, 0x00),
    k("RShift", WIRE_KEYBOARD, 0x20, 0x00),
    k("RAlt", WIRE_KEYBOARD, 0x40, 0x00),
    k("RWin", WIRE_KEYBOARD, 0x80, 0x00),
];

/// Function Keys.
pub const FUNCTION_KEYS: &[FnKey] = &[
    kb("F1", 58),
    kb("F2", 59),
    kb("F3", 60),
    kb("F4", 61),
    kb("F5", 62),
    kb("F6", 63),
    kb("F7", 64),
    kb("F8", 65),
    kb("F9", 66),
    kb("F10", 67),
    kb("F11", 68),
    kb("F12", 69),
];

/// Editing & Nav.
pub const EDITING_NAV: &[FnKey] = &[
    kb("Enter", 40),
    kb("Esc", 41),
    kb("Bksp", 42),
    kb("Tab", 43),
    kb("Space", 44),
    kb("Caps", 57),
    kb("PrtSc", 70),
    kb("ScrLk", 71),
    kb("Pause", 72),
    kb("Ins", 73),
    kb("Home", 74),
    kb("PgUp", 75),
    kb("Del", 76),
    kb("End", 77),
    kb("Right", 79),
    kb("Left", 80),
    kb("Down", 81),
    kb("Up", 82),
    kb("Menu", 101),
    kb("Num /", 84),
    kb("Num *", 85),
    kb("Num -", 86),
    kb("Num +", 87),
    kb("Num Enter", 88),
    kb("Num .", 99),
    kb("Num 1", 89),
    kb("Num 2", 90),
    kb("Num 3", 91),
    kb("Num 4", 92),
    kb("Num 5", 93),
    kb("Num 6", 94),
    kb("Num 7", 95),
    kb("Num 8", 96),
    kb("Num 9", 97),
    kb("Num 0", 98),
];

/// Media.
pub const MEDIA: &[FnKey] = &[
    media("Brightness +", 0x006f),
    media("Brightness -", 0x0070),
    media("Search", 0x0221),
    media("Browser Home", 0x0223),
    media("Browser Back", 0x0224),
    media("Browser Fwd", 0x0225),
    media("Browser Stop", 0x0226),
    media("Browser Reload", 0x0227),
    media("Browser Favs", 0x022a),
    media("Media Player", 0x0183),
    media("Email", 0x018a),
    media("This PC", 0x0194),
    media("Next Track", 0x00b5),
    media("Prev Track", 0x00b6),
    media("Stop", 0x00b7),
    media("Play/Pause", 0x00cd),
    media("Mute", 0x00e2),
    media("Volume +", 0x00e9),
    media("Volume -", 0x00ea),
    media("Mission Ctrl", 0x029f),
    media("Siri", 0x00cf),
    media("Launchpad", 0x02a0),
];

/// Windows Shortcuts.
pub const WINDOWS_SHORTCUTS: &[FnKey] = &[
    media("Zoom Out", 0x2d01),
    media("Zoom In", 0x2e01),
    media("Reset View", 0x2701),
    media("Recover", 0x1c01),
    media("Undo", 0x1d01),
    media("Select All", 0x0401),
    media("New", 0x1101),
    media("Copy", 0x0601),
    media("Cut", 0x1b01),
    media("Paste", 0x1901),
    media("Save", 0x1601),
    media("Open", 0x1201),
    media("New Item", 0x1701),
    media("Close Item", 0x1a01),
    media("Forward", 0x4f04),
    media("Back", 0x5004),
    media("IME Switch", 0x2b08),
    media("Show Desktop", 0x0708),
    media("Shortcut Open Narrative", 0x5809),
    media("Shortcut New Or Loop", 0x1708),
    media("Shortcut Action Center Or Select", 0x0408),
    media("File Explorer", 0x0808),
    media("Win Settings", 0x0c08),
    media("Lock PC", 0x0f08),
    media("Project", 0x0e08),
    media("Jump Tray", 0x0508),
    media("Xbox Bar", 0x0a08),
    media("Shortcut Reload Or Op", 0x1508),
    media("Search", 0x1608),
    media("Display", 0x1808),
    media("Context Menu", 0x1b08),
    media("Emoji", 0x3708),
    media("Start Menu", 0x2901),
    media("Taskbar", 0x2b04),
    media("Close Window", 0x3d04),
    media("Next App", 0x2904),
    media("Win Security", 0x4c05),
    media("Task Manager", 0x2903),
];

/// Mac Shortcuts.
pub const MAC_SHORTCUTS: &[FnKey] = &[
    media("Zoom Out", 0x2d08),
    media("Zoom In", 0x2e08),
    media("Actual Size", 0x2708),
    media("Redo", 0x1d0a),
    media("Undo", 0x1d08),
    media("New", 0x1108),
    media("Copy", 0x0608),
    media("Paste", 0x1908),
    media("Open", 0x1208),
    media("Close Tab", 0x1a08),
    media("Back", 0x2f08),
    media("Forward", 0x3008),
    media("Dock", 0x070c),
    media("Show Desktop", 0x4400),
    media("VoiceOver", 0x3e08),
    media("Finder", 0x2c0c),
    media("Lock Screen", 0x1409),
    media("Menu Bar", 0x4101),
    media("Spotlight", 0x2c08),
    media("Emoji", 0x2c09),
    media("Mission Ctrl", 0x5201),
    media("Browser Home", 0x0b0a),
    media("Computer", 0x060a),
    media("Bookmarks", 0x050c),
    media("Force Quit", 0x290c),
    media("Find", 0x0908),
    media("Screenshot", 0x200a),
];

/// System.
pub const SYSTEM: &[FnKey] = &[
    k("Lock Win", WIRE_SPECIAL, 0x02, 0x00),
    k("Win Layer", WIRE_SPECIAL, 0x04, 0x00),
    k("Mac Layer", WIRE_SPECIAL, 0x05, 0x00),
    k("Fn", 0x32, 0x01, 0x00),
    k("Empty", WIRE_SPECIAL, 0xff, 0x00),
];

/// Every picker group, in display order.
pub const GROUPS: &[(&str, &[FnKey])] = &[
    ("Letters", LETTERS),
    ("Numbers", NUMBERS),
    ("Punctuation", PUNCTUATION),
    ("Modifiers", MODIFIERS),
    ("Function Keys", FUNCTION_KEYS),
    ("Editing & Nav", EDITING_NAV),
    ("Media", MEDIA),
    ("Windows Shortcuts", WINDOWS_SHORTCUTS),
    ("Mac Shortcuts", MAC_SHORTCUTS),
    ("System", SYSTEM),
];

/// Name a record from the catalogue, if it is one the picker offers.
pub fn label_for(record: KeyRecord) -> Option<&'static str> {
    GROUPS
        .iter()
        .flat_map(|(_, keys)| keys.iter())
        .find(|key| key.record == record)
        .map(|key| key.label)
}
