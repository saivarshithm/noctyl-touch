use serde::{Deserialize, Serialize};

use crate::profile::Profile;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    pub version: u32,
    pub app_name: String,
    pub theme: ThemeConfig,
    pub engine: EngineConfig,
    pub overlay: OverlayConfig,
    pub privacy: PrivacyConfig,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub active_profile_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeConfig {
    pub obsidian: String,
    pub volt_lime: String,
    pub cloud: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineConfig {
    pub enabled: bool,
    pub activation_key: String,
    pub low_resource_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverlayConfig {
    pub enabled: bool,
    pub position: String,
    pub duration_ms: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrivacyConfig {
    pub telemetry_enabled: bool,
    pub local_api_enabled: bool,
    pub local_api_bind: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            app_name: "Noctyl Touch".to_string(),
            theme: ThemeConfig {
                obsidian: "#000000".to_string(),
                volt_lime: "#ffffff".to_string(),
                cloud: "#ffffff".to_string(),
            },
            engine: EngineConfig {
                enabled: true,
                activation_key: "RightCtrl".to_string(),
                low_resource_mode: true,
            },
            overlay: OverlayConfig {
                enabled: true,
                position: "bottom_center".to_string(),
                duration_ms: 300,
            },
            privacy: PrivacyConfig {
                telemetry_enabled: false,
                local_api_enabled: false,
                local_api_bind: "127.0.0.1:47831".to_string(),
            },
            active_profile_id: "global-default".into(),
            profiles: vec![Profile::global_default()],
        }
    }
}
