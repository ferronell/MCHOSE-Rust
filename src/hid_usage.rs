//! HID keyboard-page usage <-> Windows virtual-key translation.
//!
//! Only the keys a Caps chord can reasonably target are covered; letters, digits,
//! F1-F12, the punctuation row, navigation and the numpad. Unknown usages return
//! `None` rather than guessing, because a wrong mapping types the wrong character
//! into whatever the user is doing.

/// US-layout virtual-key code for a HID keyboard usage.
pub fn usage_to_vk(usage: u8) -> Option<u16> {
    Some(match usage {
        0x04..=0x1d => b'A' as u16 + (usage - 0x04) as u16,
        0x1e..=0x26 => b'1' as u16 + (usage - 0x1e) as u16,
        0x27 => b'0' as u16,
        0x28 => 0x0d,                                // Enter
        0x29 => 0x1b,                                // Esc
        0x2a => 0x08,                                // Backspace
        0x2b => 0x09,                                // Tab
        0x2c => 0x20,                                // Space
        0x2d => 0xbd,                                // -
        0x2e => 0xbb,                                // =
        0x2f => 0xdb,                                // [
        0x30 => 0xdd,                                // ]
        0x31 => 0xdc,                                // backslash
        0x33 => 0xba,                                // ;
        0x34 => 0xde,                                // '
        0x35 => 0xc0,                                // `
        0x36 => 0xbc,                                // ,
        0x37 => 0xbe,                                // .
        0x38 => 0xbf,                                // /
        0x39 => 0x14,                                // CapsLock
        0x3a..=0x45 => 0x70 + (usage - 0x3a) as u16, // F1..F12
        0x49 => 0x2d,                                // Insert
        0x4a => 0x24,                                // Home
        0x4b => 0x21,                                // PageUp
        0x4c => 0x2e,                                // Delete
        0x4d => 0x23,                                // End
        0x4e => 0x22,                                // PageDown
        0x4f => 0x27,                                // Right
        0x50 => 0x25,                                // Left
        0x51 => 0x28,                                // Down
        0x52 => 0x26,                                // Up
        0x53 => 0x90,                                // NumLock
        0x54 => 0x6f,                                // Numpad /
        0x55 => 0x6a,                                // Numpad *
        0x56 => 0x6d,                                // Numpad -
        0x57 => 0x6b,                                // Numpad +
        0x58 => 0x0d,                                // Numpad Enter
        0x59..=0x61 => 0x61 + (usage - 0x59) as u16, // Numpad 1..9
        0x62 => 0x60,                                // Numpad 0
        0x63 => 0x6e,                                // Numpad .
        _ => return None,
    })
}

/// Windows virtual-key code for a HID keyboard usage, when the key is one the
/// chord engine recognises. The reverse of [`usage_to_vk`] for the same range.
pub fn vk_to_usage(vk: u16) -> Option<u8> {
    Some(match vk {
        vk if (b'A' as u16..=b'Z' as u16).contains(&vk) => 0x04 + (vk - b'A' as u16) as u8,
        vk if (b'1' as u16..=b'9' as u16).contains(&vk) => 0x1e + (vk - b'1' as u16) as u8,
        0x30 => 0x27,
        0x0d => 0x28,
        0x1b => 0x29,
        0x08 => 0x2a,
        0x09 => 0x2b,
        0x20 => 0x2c,
        0xbd => 0x2d,
        0xbb => 0x2e,
        0xdb => 0x2f,
        0xdd => 0x30,
        0xdc => 0x31,
        0xba => 0x33,
        0xde => 0x34,
        0xc0 => 0x35,
        0xbc => 0x36,
        0xbe => 0x37,
        0xbf => 0x38,
        0x14 => 0x39,
        vk if (0x70..=0x7b).contains(&vk) => 0x3a + (vk - 0x70) as u8,
        0x2d => 0x49,
        0x24 => 0x4a,
        0x21 => 0x4b,
        0x2e => 0x4c,
        0x23 => 0x4d,
        0x22 => 0x4e,
        0x27 => 0x4f,
        0x25 => 0x50,
        0x28 => 0x51,
        0x26 => 0x52,
        0x90 => 0x53,
        0x6f => 0x54,
        0x6a => 0x55,
        0x6d => 0x56,
        0x6b => 0x57,
        0x60 => 0x62,
        0x61..=0x69 => 0x58 + (vk - 0x60) as u8,
        0x6e => 0x63,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mapped_usage_round_trips() {
        // Numpad Enter and the main Enter share VK_RETURN, so exclude the former.
        for usage in 0x04..=0x63u8 {
            if usage == 0x58 {
                continue;
            }
            if let Some(vk) = usage_to_vk(usage) {
                assert_eq!(
                    vk_to_usage(vk),
                    Some(usage),
                    "usage {usage:#04x} -> vk {vk:#04x}"
                );
            }
        }
    }

    #[test]
    fn digit_row_and_function_row_are_correct() {
        assert_eq!(usage_to_vk(0x1e), Some(0x31)); // 1
        assert_eq!(usage_to_vk(0x27), Some(0x30)); // 0
        assert_eq!(usage_to_vk(0x3a), Some(0x70)); // F1
        assert_eq!(usage_to_vk(0x45), Some(0x7b)); // F12
    }

    #[test]
    fn unknown_usages_are_not_guessed() {
        assert_eq!(usage_to_vk(0x00), None);
        assert_eq!(usage_to_vk(0x73), None);
        assert_eq!(vk_to_usage(0x05), None);
    }
}
