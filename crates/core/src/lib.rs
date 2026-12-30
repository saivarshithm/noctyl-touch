pub mod actions;
pub mod config;
pub mod gestures;
pub mod profile;

pub use actions::{Action, ActionType};
pub use config::AppConfig;
pub use gestures::{Binding, Edge, GestureKind, TouchPoint, Trigger};
pub use profile::Profile;

pub const APP_NAME: &str = "Noctyl Touch";
pub const TAGLINE: &str = "Your touchpad, reforged.";

pub fn default_config_json_pretty() -> String {
    let cfg = AppConfig::default();
    serde_json::to_string_pretty(&cfg).unwrap_or_else(|_| "{}".to_string())
}
