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

/// Firmware keymap record index for a physical `position`, derived from a live
/// read of layer 0 on an Ace 68 V2-III.  Returns `None` for positions that are
/// not addressable as ordinary layer keys (currently the `Fn` key).
pub const fn key_index(position: u8) -> Option<usize> {
    match position {
        0 => Some(4),
        1 => Some(0),
        2 => Some(16),
        3 => Some(5),
        4 => Some(70),
        5 => Some(9),
        6 => Some(1),
        10 => Some(81),
        11 => Some(82),
        12 => Some(36),
        13 => Some(25),
        14 => Some(30),
        15 => Some(29),
        16 => Some(21),
        18 => Some(13),
        20 => Some(44),
        21 => Some(40),
        22 => Some(56),
        23 => Some(45),
        24 => Some(10),
        25 => Some(49),
        26 => Some(41),
        27 => Some(54),
        28 => Some(50),
        30 => Some(64),
        31 => Some(60),
        32 => Some(76),
        33 => Some(65),
        34 => Some(55),
        35 => Some(69),
        36 => Some(61),
        37 => Some(74),
        40 => Some(6),
        41 => Some(2),
        42 => Some(18),
        43 => Some(7),
        44 => Some(8),
        45 => Some(11),
        46 => Some(3),
        47 => Some(12),
        48 => Some(34),
        50 => Some(26),
        51 => Some(22),
        52 => Some(38),
        53 => Some(27),
        54 => Some(28),
        55 => Some(31),
        56 => Some(23),
        57 => Some(32),
        58 => Some(33),
        60 => Some(46),
        61 => Some(80),
        62 => Some(58),
        63 => Some(47),
        64 => Some(68),
        66 => Some(43),
        67 => Some(52),
        68 => Some(53),
        70 => Some(66),
        71 => Some(83),
        72 => Some(78),
        73 => Some(67),
        74 => Some(48),
        75 => Some(71),
        76 => Some(63),
        77 => Some(72),
        78 => Some(73),
        _ => None,
    }
}

/// Look up a physical key by firmware position.
pub fn by_position(position: u8) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.position == position)
}

/// Look up a physical key by its default HID usage.
pub fn by_hid_usage(hid_usage: u16) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.hid_usage == hid_usage)
}
