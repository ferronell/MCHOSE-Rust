use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MCHOSE_VENDOR_ID: u16 = 0x3837;
pub const ACE68_V2_PRODUCT_ID: u16 = 0x3024;
pub const VENDOR_USAGE_PAGE: u16 = 0xff00;

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("failed to initialize HID: {0}")]
    Initialization(String),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub product_name: Option<String>,
    pub serial_number: Option<String>,
    pub manufacturer: Option<String>,
    pub usage_page: u16,
    pub usage: u16,
    pub interface_number: i32,
}

impl DeviceInfo {
    /// Configuration is exposed on the vendor-defined interface, not the
    /// ordinary keyboard input interface.
    pub fn model_id(&self) -> Option<&'static str> {
        match (self.vendor_id, self.product_id, self.usage_page) {
            (MCHOSE_VENDOR_ID, ACE68_V2_PRODUCT_ID, VENDOR_USAGE_PAGE) => Some("ace68_v2_iii"),
            _ => None,
        }
    }
}

/// Enumerate only known configuration interfaces. This does not open devices
/// or send any reports.
pub fn enumerate_keyboards() -> Result<Vec<DeviceInfo>, DeviceError> {
    let api =
        hidapi::HidApi::new().map_err(|error| DeviceError::Initialization(error.to_string()))?;
    let mut devices = api
        .device_list()
        .filter(|device| device.vendor_id() == MCHOSE_VENDOR_ID)
        .filter(|device| device.usage_page() == VENDOR_USAGE_PAGE)
        .map(|device| DeviceInfo {
            path: device.path().to_string_lossy().into_owned(),
            vendor_id: device.vendor_id(),
            product_id: device.product_id(),
            product_name: device.product_string().map(str::to_owned),
            serial_number: device.serial_number().map(str::to_owned),
            manufacturer: device.manufacturer_string().map(str::to_owned),
            usage_page: device.usage_page(),
            usage: device.usage(),
            interface_number: device.interface_number(),
        })
        .filter(|device| device.model_id().is_some())
        .collect::<Vec<_>>();
    devices.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(devices)
}
