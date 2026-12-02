use mchose::models::ace68_v2;

#[test]
fn model_exposes_the_69_real_firmware_positions() {
    assert_eq!(ace68_v2::KEYS.len(), 69);
    assert!(ace68_v2::KEYS.iter().all(|key| key.position < 80));
}

#[test]
fn position_lookup_matches_the_vendor_layout() {
    assert_eq!(ace68_v2::by_position(0).unwrap().hid_usage, 20);
    assert_eq!(ace68_v2::by_position(76).unwrap().hid_usage, 44);
    assert_eq!(ace68_v2::by_position(17).unwrap().hid_usage, 135);
    assert!(ace68_v2::by_position(8).is_none());
    assert!(ace68_v2::by_position(127).is_none());
}

#[test]
fn hid_usages_are_unique_and_positions_are_sorted() {
    let mut usages = ace68_v2::KEYS
        .iter()
        .map(|key| key.hid_usage)
        .collect::<Vec<_>>();
    usages.sort_unstable();
    usages.dedup();
    assert_eq!(usages.len(), ace68_v2::KEYS.len());
    assert!(
        ace68_v2::KEYS
            .windows(2)
            .all(|pair| pair[0].position < pair[1].position)
    );
}

#[test]
fn firmware_and_boot_identities_are_separate() {
    assert_eq!(ace68_v2::PRODUCT_ID, 0x3024);
    assert_eq!(ace68_v2::BOOT_PRODUCT_ID, 0x3025);
}
