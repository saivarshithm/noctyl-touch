use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActionType {
    KeyCombo,
    Media,
    System,
    Window,
    Browser,
    AppLaunch,
    Url,
    Command,
    Text,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub action_type: ActionType,
    #[serde(default)]
    pub payload: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub enabled: bool,
}

impl Action {
    pub fn key_combo(id: &str, label: &str, combo: &str, category: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            action_type: ActionType::KeyCombo,
            payload: combo.to_string(),
            category: category.to_string(),
            enabled: true,
        }
    }
}
