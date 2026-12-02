//! Per-profile function configuration (`0x05` read / `0x06` write, 64 bytes).
//!
//! Byte layout recovered from the vendor M-HUB functions `ef` (parse) and `eh`
//! (apply) in chunk `1266-*.js`, plus the R/G/B triplets `el`/`ec` writes.
//! A live no-op write of all 64 bytes round-trips byte-for-byte on the ACE68
//! V2-III (examples/config_write.rs), so the layout below is the one this
//! firmware uses — it is deliberately lossless: unknown bytes are preserved.
//!
//! ```text
//! [0..3]   header/version ("50 01 aa bb" on profile 0)
//! [1]      low nibble  = mac mode
//! [4]      low nibble  = report rate, high nibble = tick rate
//! [5]      dead zone
//! [6]      bit0 lock Win, bit1 lock Alt+Tab, bit2 lock Alt+F4
//! [7]      bit0 tachyon mode, bit1 bottom RT, bit2 travel check,
//!          bit3 debug, bits5-7 debounce level
//! [8..14]  main lighting: effect, brightness, speed(4-n), direct,
//!          custom-colour-disabled, colour index
//! [14..17] main lighting colour (R,G,B)
//! [20]     RT smart value
//! [23]     light scope index
//! [24..32] side lighting: effect, brightness, speed, disabled, and RGB
//! [32]     bits0-6 battery, bit7 charging
//! [33]     roller type
//! [34]     work mode
//! [35]     sleep time
//! [36]     sleep mode
//! [37]     RF/BT channel
//! [38]     report rate (2.4G)
//! [40..43] calibration RGB
//! [44..52] side lighting 2
//! ```

use serde::{Deserialize, Serialize};

/// Size of one profile's function-config block on the wire.
pub const FUNC_CONFIG_SIZE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    fn from(bytes: &[u8]) -> Self {
        Self::new(bytes[0], bytes[1], bytes[2])
    }
}

/// Reported function-config values, decoded from the 64-byte block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuncConfig {
    pub profile: u8,
    pub mac_mode: u8,
    pub report_rate: u8,
    pub tick_rate: u8,
    pub dead_zone: u8,
    pub lock_win: bool,
    pub lock_alt_tab: bool,
    pub lock_alt_f4: bool,
    pub tachyon_mode: bool,
    pub bottom_rt: bool,
    pub travel_check: bool,
    pub debug_mode: bool,
    pub debounce_level: u8,
    pub rt_smart: u8,
    pub main_effect: u8,
    pub main_brightness: u8,
    /// Speed as the UI shows it (the wire stores `4 - speed`).
    pub main_speed: u8,
    pub main_direct: u8,
    pub main_color_disabled: bool,
    pub main_colour_index: u8,
    pub main_colour: Rgb,
    pub side_effect: u8,
    pub side_brightness: u8,
    pub side_speed: u8,
    pub side_color_disabled: bool,
    pub side_colour: Rgb,
    pub battery_percent: u8,
    pub charging: bool,
    pub roller_type: u8,
    pub work_mode: u8,
    pub sleep_time: u8,
    pub sleep_mode: u8,
    pub rf_channel: u8,
    pub report_rate_24g: u8,
    pub calibration: Rgb,
}

impl FuncConfig {
    /// Decode one 64-byte block for `profile`.
    pub fn parse(profile: u8, block: &[u8]) -> Option<Self> {
        if block.len() < FUNC_CONFIG_SIZE {
            return None;
        }
        Some(Self {
            profile,
            mac_mode: block[1] & 0x0f,
            report_rate: block[4] & 0x0f,
            tick_rate: (block[4] >> 4) & 0x0f,
            dead_zone: block[5],
            lock_win: block[6] & 1 != 0,
            lock_alt_tab: block[6] >> 1 & 1 != 0,
            lock_alt_f4: block[6] >> 2 & 1 != 0,
            tachyon_mode: block[7] & 1 != 0,
            bottom_rt: block[7] >> 1 & 1 != 0,
            travel_check: block[7] >> 2 & 1 != 0,
            debug_mode: block[7] >> 3 & 1 != 0,
            debounce_level: (block[7] >> 5) & 0x07,
            rt_smart: block[20],
            main_effect: block[8],
            main_brightness: block[9],
            main_speed: 4u8.saturating_sub(block[10]),
            main_direct: block[11],
            main_color_disabled: block[12] != 0,
            main_colour_index: block[13],
            main_colour: Rgb::from(&block[14..17]),
            side_effect: block[24],
            side_brightness: block[25],
            side_speed: 4u8.saturating_sub(block[26]),
            side_color_disabled: block[27] != 0,
            side_colour: Rgb::from(&block[29..32]),
            battery_percent: block[32] & 0x7f,
            charging: block[32] >> 7 & 1 != 0,
            roller_type: block[33],
            work_mode: block[34],
            sleep_time: block[35],
            sleep_mode: block[36],
            rf_channel: block[37],
            report_rate_24g: block[38],
            calibration: Rgb::from(&block[40..43]),
        })
    }

    /// Apply these values onto a block, leaving every other byte untouched.
    pub fn apply(&self, block: &mut [u8]) -> bool {
        if block.len() < FUNC_CONFIG_SIZE {
            return false;
        }
        block[1] = (block[1] & 0xf0) | (self.mac_mode & 0x0f);
        block[4] = (block[4] & 0xf0) | (self.report_rate & 0x0f);
        block[5] = self.dead_zone;
        block[6] = (block[6] & !0b0111)
            | u8::from(self.lock_win)
            | (u8::from(self.lock_alt_tab) << 1)
            | (u8::from(self.lock_alt_f4) << 2);
        block[7] = (block[7] & !0b1110_1111)
            | u8::from(self.tachyon_mode)
            | (u8::from(self.bottom_rt) << 1)
            | (u8::from(self.travel_check) << 2)
            | (u8::from(self.debug_mode) << 3)
            | ((self.debounce_level & 0x07) << 5);
        block[20] = self.rt_smart;
        block[8] = self.main_effect;
        block[9] = self.main_brightness;
        block[10] = 4u8.saturating_sub(self.main_speed);
        block[11] = self.main_direct;
        block[12] = u8::from(self.main_color_disabled);
        block[13] = self.main_colour_index;
        block[14] = self.main_colour.r;
        block[15] = self.main_colour.g;
        block[16] = self.main_colour.b;
        block[24] = self.side_effect;
        block[25] = self.side_brightness;
        block[26] = 4u8.saturating_sub(self.side_speed);
        block[27] = u8::from(self.side_color_disabled);
        block[29] = self.side_colour.r;
        block[30] = self.side_colour.g;
        block[31] = self.side_colour.b;
        block[40] = self.calibration.r;
        block[41] = self.calibration.g;
        block[42] = self.calibration.b;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real read from profile 0 of the test board.
    const SAMPLE: [u8; FUNC_CONFIG_SIZE] = [
        0x50, 0x01, 0xaa, 0xbb, 0x01, 0x01, 0x00, 0x03, 0x0e, 0x64, 0x00, 0x00, 0x00, 0x00, 0xff,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x01, 0x00, 0x00, 0x00, 0x64, 0x02, 0x01, 0x01, 0xff,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0x10, 0x10,
        0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10,
        0x10, 0x10, 0x10, 0x10,
    ];

    #[test]
    fn parses_a_live_block() {
        let config = FuncConfig::parse(0, &SAMPLE).unwrap();
        assert_eq!(config.debounce_level, 0);
        assert_eq!(config.main_effect, 0x0e);
        assert_eq!(config.main_brightness, 0x64);
        assert_eq!(config.rt_smart, 5);
        assert_eq!(config.battery_percent, 0);
        assert!(!config.charging);
        assert_eq!(config.calibration, Rgb::new(0xff, 0xff, 0xff));
    }

    #[test]
    fn a_no_op_apply_reproduces_the_block() {
        let config = FuncConfig::parse(0, &SAMPLE).unwrap();
        let mut block = SAMPLE;
        assert!(config.apply(&mut block));
        assert_eq!(block, SAMPLE);
    }

    #[test]
    fn toggles_round_trip_through_bytes() {
        let mut config = FuncConfig::parse(0, &SAMPLE).unwrap();
        config.lock_win = true;
        config.lock_alt_tab = true;
        config.lock_alt_f4 = true;
        config.debounce_level = 5;
        config.main_speed = 3;
        config.side_speed = 1;
        config.main_colour = Rgb::new(1, 2, 3);

        let mut block = SAMPLE;
        config.apply(&mut block);
        let back = FuncConfig::parse(0, &block).unwrap();

        assert!(back.lock_win && back.lock_alt_tab && back.lock_alt_f4);
        assert_eq!(back.debounce_level, 5);
        assert_eq!(back.main_speed, 3);
        assert_eq!(back.side_speed, 1);
        assert_eq!(back.main_colour, Rgb::new(1, 2, 3));
        // Untouched bytes survive.
        assert_eq!(back.tick_rate, config.tick_rate);
    }

    #[test]
    fn a_short_block_is_rejected() {
        assert!(FuncConfig::parse(0, &[0u8; 8]).is_none());
    }
}
