use mchose::device::DeviceInfo;

fn make(usage_page: u16, usage: u16, interface_number: i32) -> DeviceInfo {
    DeviceInfo {
        path: "test-path".into(),
        vendor_id: 0x3837,
        product_id: 0x3024,
        product_name: Some("Ace 68 V2-III".into()),
        serial_number: None,
        manufacturer: None,
        usage_page,
        usage,
        interface_number,
    }
}

#[test]
fn ace68_v2_config_interface_is_selected() {
    // Live board: MI_01, usage_page=0x0001, usage=0x0000.
    let keyboard = make(0x0001, 0x0000, 1);
    assert_eq!(keyboard.model_id(), Some("ace68_v2_iii"));
}

#[test]
fn ace68_standard_keyboard_interface_is_not_a_configuration_channel() {
    // Boot keyboard collection (MI_00 / MI_02 Col01).
    let input = make(0x0001, 0x0006, 0);
    assert_eq!(input.model_id(), None);
}

#[test]
fn ace68_vendor_ff00_is_not_the_normal_mode_config_channel() {
    // 0xff00 only appears in boot/DFU mode (PID 0x3025), not on PID 0x3024.
    let boot_like = make(0xff00, 0x0001, 0);
    assert_eq!(boot_like.model_id(), None);
}

#[test]
fn wrong_vendor_is_rejected() {
    let mut other = make(0x0001, 0x0000, 1);
    other.vendor_id = 0xdead;
    assert_eq!(other.model_id(), None);
}
