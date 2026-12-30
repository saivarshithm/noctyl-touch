//! Windows platform adapter (Phase 0 scaffold).
//!
//! Real Precision Touchpad / Raw Input integration will be implemented in Phase 1.

use noctyl_core::AppConfig;

#[derive(Debug, Clone)]
pub struct DeviceStatus {
    pub supported: bool,
    pub name: String,
    pub notes: String,
}

pub fn probe_device() -> DeviceStatus {
    // Placeholder for Phase 0. Phase 1 will use Windows Raw Input / HID.
    DeviceStatus {
        supported: cfg!(windows),
        name: "Precision Touchpad (probe pending)".to_string(),
        notes: "Phase 0 scaffold: Windows input hook not implemented yet.".to_string(),
    }
}

pub fn default_runtime_config() -> AppConfig {
    AppConfig::default()
}
