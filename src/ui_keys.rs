//! Assignable key targets for the remap panel.

use crate::profile::KeyBinding;

/// A named, assignable key target.
pub struct AssignableKey {
    pub label: &'static str,
    pub binding: KeyBinding,
}

const fn a(label: &'static str, usage: u16) -> AssignableKey {
    AssignableKey {
        label,
        binding: KeyBinding::from_usage(usage),
    }
}

/// Media/control assignments use the consumer-page usages the ACE68 firmware
/// expects (e.g. Play/Pause = 0x00CD).
const fn am(label: &'static str, usage: u16) -> AssignableKey {
    AssignableKey {
        label,
        binding: KeyBinding::media(usage),
    }
}

/// Keys offered in the assignment picker, grouped for the UI.
pub const ASSIGNABLE: &[(&str, &[AssignableKey])] = &[
    (
        "Letters",
        &[
            a("A", 4),
            a("B", 5),
            a("C", 6),
            a("D", 7),
            a("E", 8),
            a("F", 9),
            a("G", 10),
            a("H", 11),
            a("I", 12),
            a("J", 13),
            a("K", 14),
            a("L", 15),
            a("M", 16),
            a("N", 17),
            a("O", 18),
            a("P", 19),
            a("Q", 20),
            a("R", 21),
            a("S", 22),
            a("T", 23),
            a("U", 24),
            a("V", 25),
            a("W", 26),
            a("X", 27),
            a("Y", 28),
            a("Z", 29),
        ],
    ),
    (
        "Numbers",
        &[
            a("1", 30),
            a("2", 31),
            a("3", 32),
            a("4", 33),
            a("5", 34),
            a("6", 35),
            a("7", 36),
            a("8", 37),
            a("9", 38),
            a("0", 39),
        ],
    ),
    (
        "Modifiers",
        &[
            a("LCtrl", 224),
            a("LShift", 225),
            a("LAlt", 226),
            a("LWin", 227),
            a("RCtrl", 228),
            a("RShift", 229),
            a("RAlt", 230),
            a("RWin", 231),
        ],
    ),
    (
        "Controls",
        &[
            a("Esc", 41),
            a("Enter", 40),
            a("Backspace", 42),
            a("Tab", 43),
            a("Space", 44),
            a("CapsLock", 57),
            a("Delete", 76),
            a("Insert", 73),
            a("Home", 74),
            a("End", 77),
            a("PgUp", 75),
            a("PgDn", 78),
            a("PrintScr", 70),
            a("ScrollLock", 71),
            a("Pause", 72),
        ],
    ),
    (
        "Arrows",
        &[a("Up", 82), a("Down", 81), a("Left", 80), a("Right", 79)],
    ),
    (
        "Function",
        &[
            a("F1", 58),
            a("F2", 59),
            a("F3", 60),
            a("F4", 61),
            a("F5", 62),
            a("F6", 63),
            a("F7", 64),
            a("F8", 65),
            a("F9", 66),
            a("F10", 67),
            a("F11", 68),
            a("F12", 69),
        ],
    ),
    (
        "Punctuation",
        &[
            a("-", 45),
            a("=", 46),
            a("[", 47),
            a("]", 48),
            a("\\", 49),
            a(";", 51),
            a("'", 52),
            a("`", 53),
            a(",", 54),
            a(".", 55),
            a("/", 56),
        ],
    ),
    (
        "Media",
        &[
            am("VolUp", 0x00e9),
            am("VolDown", 0x00ea),
            am("Mute", 0x00e2),
            am("Play/Pause", 0x00cd),
            am("Stop", 0x00b7),
            am("Prev", 0x00b6),
            am("Next", 0x00b5),
        ],
    ),
    (
        "Mouse",
        &[
            a("Mouse Left", 300),
            a("Mouse Right", 301),
            a("Mouse Middle", 302),
            a("Mouse Back", 303),
            a("Mouse Forward", 304),
        ],
    ),
];
