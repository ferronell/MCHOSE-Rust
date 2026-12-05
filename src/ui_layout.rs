//! Physical ACE68 V2 key layout for the UI: rows of `(label, position)` keys.
//!
//! The firmware matrix is column-major (`position = column * 10 + row`), so the
//! visual rows below are reconstructed from the position table, not from the
//! order the vendor layout chunk lists keys in.

/// A key in the visual layout: display label and firmware position.
pub struct LayoutKey {
    pub label: &'static str,
    pub position: u8,
    /// Width in key units (1.0 = standard key).
    pub width: f32,
}

const fn k(label: &'static str, position: u8) -> LayoutKey {
    LayoutKey {
        label,
        position,
        width: 1.0,
    }
}

const fn kw(label: &'static str, position: u8, width: f32) -> LayoutKey {
    LayoutKey {
        label,
        position,
        width,
    }
}

/// Physical rows, left to right, top to bottom.
pub const ROWS: &[&[LayoutKey]] = &[
    &[
        k("Esc", 50),
        k("1", 30),
        k("2", 51),
        k("3", 41),
        k("4", 31),
        k("5", 52),
        k("6", 72),
        k("7", 32),
        k("8", 53),
        k("9", 73),
        k("0", 33),
        k("-", 3),
        k("=", 54),
        kw("Bksp", 44, 2.0),
        k("Del", 4),
    ],
    &[
        kw("Tab", 70, 1.5),
        k("Q", 0),
        k("W", 71),
        k("E", 1),
        k("R", 21),
        k("T", 42),
        k("Y", 2),
        k("U", 63),
        k("I", 43),
        k("O", 13),
        k("P", 23),
        k("[", 64),
        k("]", 74),
        kw("\\", 14, 1.5),
        k("PgUp", 24),
    ],
    &[
        kw("Caps", 60, 1.75),
        k("A", 10),
        k("S", 61),
        k("D", 11),
        k("F", 62),
        k("G", 12),
        k("H", 22),
        k("J", 46),
        k("K", 26),
        k("L", 47),
        k(";", 67),
        k("'", 77),
        kw("Enter", 48, 2.25),
        k("PgDn", 28),
    ],
    &[
        kw("LShift", 40, 2.25),
        k("Z", 20),
        k("X", 25),
        k("C", 15),
        k("V", 5),
        k("B", 35),
        k("N", 66),
        k("M", 56),
        k(",", 16),
        k(".", 6),
        k("/", 57),
        kw("RShift", 27, 1.75),
        k("Up", 68),
        k("Ins", 34),
    ],
    &[
        kw("LCtrl", 45, 1.25),
        kw("Win", 75, 1.25),
        kw("LAlt", 55, 1.25),
        kw("Space", 76, 6.25),
        kw("RAlt", 36, 1.25),
        k("Fn", 7),
        kw("RCtrl", 37, 1.25),
        k("Left", 58),
        k("Down", 78),
        k("Right", 18),
    ],
];
