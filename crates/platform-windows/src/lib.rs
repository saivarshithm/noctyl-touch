//! Windows platform adapter for Noctyl Touch.
//!
//! - Precision Touchpad Raw Input HID listener (event-driven, no polling)
//! - Right Ctrl hold-to-activate keyboard hook
//! - Windows SendInput action execution

pub mod actions;
#[cfg(windows)]
mod panel;
pub mod hid_report;
#[cfg(windows)]
pub mod raw_input;
#[cfg(windows)]
mod ptp_device;

use noctyl_core::{AppConfig, EngineEvent, Profile};
use serde::{Deserialize, Serialize};

#[cfg(windows)]
pub use raw_input::win::RuntimeHandle;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DeviceStatus {
    pub supported: bool,
    pub name: String,
    pub notes: String,
}

#[derive(Debug, Clone, Default)]
pub struct RuntimeOptions {
    pub profile: Option<Profile>,
    pub config: Option<AppConfig>,
}

#[cfg(windows)]
pub fn probe_device() -> DeviceStatus {
    raw_input::win::probe_device()
}

#[cfg(not(windows))]
pub fn probe_device() -> DeviceStatus {
    DeviceStatus {
        supported: false,
        name: "Windows only".into(),
        notes: "This adapter only runs on Windows.".into(),
    }
}

#[cfg(windows)]
pub fn start_runtime(
    options: RuntimeOptions,
    event_tx: Option<std::sync::mpsc::Sender<EngineEvent>>,
) -> std::io::Result<raw_input::win::RuntimeHandle> {
    raw_input::win::start_runtime(options, event_tx)
}

pub fn default_runtime_config() -> AppConfig {
    AppConfig::default()
}

#[cfg(windows)]
pub fn local_day() -> u64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    u64::from(t.wYear)*10000 + u64::from(t.wMonth)*100 + u64::from(t.wDay)
}
