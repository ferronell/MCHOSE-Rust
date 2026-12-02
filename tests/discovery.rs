use mchose::device::DeviceInfo;

#[test]
fn ace68_v2_is_selected_only_by_its_vendor_interface() {
    let keyboard = DeviceInfo {
        path: "test-path".into(),
        vendor_id: 0x3837,
        product_id: 0x3024,
        product_name: Some("Ace 68 V2".into()),
        serial_number: None,
        manufacturer: None,
        usage_page: 0xff00,
        usage: 1,
        interface_number: 1,
    };

    assert_eq!(keyboard.model_id(), Some("ace68_v2_iii"));
}

#[test]
fn ace68_standard_keyboard_interface_is_not_a_configuration_channel() {
    let input = DeviceInfo {
        path: "input".into(),
        vendor_id: 0x3837,
        product_id: 0x3024,
        product_name: None,
        serial_number: None,
        manufacturer: None,
        usage_page: 1,
        usage: 6,
        interface_number: 0,
    };

    assert_eq!(input.model_id(), None);
}
