pub mod actions;
pub mod config;
pub mod engine;
pub mod gestures;
pub mod input;
pub mod profile;

pub use actions::{Action, ActionType};
pub use config::AppConfig;
pub use engine::{EngineConfig, EngineEvent, EngineMode, GestureEngine};
pub use gestures::{Binding, Corner, Edge, GestureKind, TouchPoint, Trigger};
pub use input::{ContactPhase, TouchContact, TouchFrame};
pub use profile::Profile;

pub const APP_NAME: &str = "Noctyl Touch";
pub const TAGLINE: &str = "Your touchpad, reforged.";

pub fn default_config_json_pretty() -> String {
    let cfg = AppConfig::default();
    serde_json::to_string_pretty(&cfg).unwrap_or_else(|_| "{}".to_string())
}
