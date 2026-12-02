//! ACE68 V2 (超竞版) model definition.
//!
//! Recovered from the M HUB renderer layout chunk `Ace68V2-nNjtZauC.js`.
//! `position` is the firmware keymap index (`command.index`) used by the
//! keymap encoders; `hid_usage` is the keyboard-page usage in that chunk.

pub const MODEL_ID: &str = "ace68_v2_iii";
pub const DISPLAY_NAME: &str = "Ace 68 V2";
pub const VENDOR_ID: u16 = 0x3837;
pub const PRODUCT_ID: u16 = 0x3024;
pub const BOOT_PRODUCT_ID: u16 = 0x3025;
pub const VENDOR_USAGE_PAGE: u16 = 0xff00;
/// The normal-mode MI_01 collection declares no HID report IDs, so WebHID and
/// hidapi both use report ID 0. The same value seeds the vendor checksum.
pub const REPORT_ID: u8 = 0;
pub const FIRMWARE_MIN: u16 = 107;

pub struct Key {
    pub position: u8,
    pub hid_usage: u16,
    pub name: &'static str,
}

const fn key(position: u8, hid_usage: u16, name: &'static str) -> Key {
    Key {
        position,
        hid_usage,
        name,
    }
}

/// Every physical key the firmware addresses, sorted by `position`.
pub const KEYS: &[Key] = &[
    key(0, 20, "Q"),
    key(1, 8, "E"),
    key(2, 28, "Y"),
    key(3, 45, "_/-"),
    key(4, 76, "Del"),
    key(5, 25, "V"),
    key(6, 55, ">/."),
    key(7, 1, "FN1"),
    key(10, 4, "A"),
    key(11, 7, "D"),
    key(12, 10, "G"),
    key(13, 18, "O"),
    key(14, 49, "|/\\"),
    key(15, 6, "C"),
    key(16, 54, "</,"),
    key(17, 135, ""),
    key(18, 79, "ArrowLeft"),
    key(20, 29, "Z"),
    key(21, 21, "R"),
    key(22, 11, "H"),
    key(23, 19, "P"),
    key(24, 75, "PgUp"),
    key(25, 27, "X"),
    key(26, 14, "K"),
    key(27, 229, "RShift"),
    key(28, 78, "PgDn"),
    key(30, 30, "!/1"),
    key(31, 33, "$/4"),
    key(32, 36, "&/7"),
    key(33, 39, ")/0"),
    key(34, 73, "Ins"),
    key(35, 5, "B"),
    key(36, 230, "RAlt"),
    key(37, 228, "RCtrl"),
    key(40, 225, "LShift"),
    key(41, 32, "#/3"),
    key(42, 23, "T"),
    key(43, 12, "I"),
    key(44, 42, "Bksp"),
    key(45, 224, "LCtrl"),
    key(46, 13, "J"),
    key(47, 15, "L"),
    key(48, 40, "Enter"),
    key(50, 41, "Esc"),
    key(51, 31, "@/2"),
    key(52, 34, "%/5"),
    key(53, 37, "*/8"),
    key(54, 46, "+/="),
    key(55, 226, "LAlt"),
    key(56, 16, "M"),
    key(57, 56, "?//"),
    key(58, 80, "ArrowRight"),
    key(60, 57, "Caps"),
    key(61, 22, "S"),
    key(62, 9, "F"),
    key(63, 24, "U"),
    key(64, 47, "{/["),
    key(66, 17, "N"),
    key(67, 51, ":/;"),
    key(68, 82, "ArrowUp"),
    key(70, 43, "Tab"),
    key(71, 26, "W"),
    key(72, 35, "^/6"),
    key(73, 38, "(/9"),
    key(74, 48, "}/]"),
    key(75, 227, "Win"),
    key(76, 44, "Space"),
    key(77, 52, "\"/'"),
    key(78, 81, "ArrowDown"),
];

/// Look up a physical key by firmware position.
pub fn by_position(position: u8) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.position == position)
}

/// Look up a physical key by its default HID usage.
pub fn by_hid_usage(hid_usage: u16) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.hid_usage == hid_usage)
}
