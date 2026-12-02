//! Per-model layout tables and device identities.

pub mod ace68_v2;

/// A supported keyboard model.
pub struct Model {
    pub id: &'static str,
    pub display_name: &'static str,
    pub vendor_id: u16,
    pub product_id: u16,
    pub boot_product_id: u16,
    pub report_id: u8,
    pub keys: &'static [ace68_v2::Key],
}

pub const MODELS: &[Model] = &[Model {
    id: ace68_v2::MODEL_ID,
    display_name: ace68_v2::DISPLAY_NAME,
    vendor_id: ace68_v2::VENDOR_ID,
    product_id: ace68_v2::PRODUCT_ID,
    boot_product_id: ace68_v2::BOOT_PRODUCT_ID,
    report_id: ace68_v2::REPORT_ID,
    keys: ace68_v2::KEYS,
}];

/// Resolve a model from USB identifiers.
pub fn by_usb_ids(vendor_id: u16, product_id: u16) -> Option<&'static Model> {
    MODELS
        .iter()
        .find(|model| model.vendor_id == vendor_id && model.product_id == product_id)
}

/// Resolve a model from a product string, matching the vendor's own
/// whitespace-insensitive substring rule.
pub fn by_product_name(product_name: &str) -> Option<&'static Model> {
    let normalized = product_name
        .trim_start_matches("MCHOSE ")
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    MODELS.iter().find(|model| {
        normalized.contains(&model.id.replace('_', ""))
            || normalized.contains(&model.display_name.replace(' ', "").to_ascii_lowercase())
    })
}
