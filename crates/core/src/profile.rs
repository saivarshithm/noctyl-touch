use serde::{Deserialize, Serialize};

use crate::{actions::Action, gestures::Binding};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub is_global: bool,
    #[serde(default)]
    pub app_matchers: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub bindings: Vec<Binding>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub draw_templates: std::collections::BTreeMap<String, Vec<(f32, f32)>>,
}

impl Profile {
    pub fn global_default() -> Self {
        Self {
            id: "global-default".to_string(),
            name: "Global Default".to_string(),
            is_global: true,
            app_matchers: vec![],
            enabled: true,
            draw_templates: Default::default(),
            bindings: vec![
                Binding {
                    id: "edge-left-brightness".to_string(),
                    enabled: true,
                    trigger: crate::gestures::Trigger::EdgeSlide {
                        edge: crate::gestures::Edge::Left,
                    },
                    action_id: "system.brightness".to_string(),
                    sensitivity: 1.0,
                },
                Binding {
                    id: "edge-right-volume".to_string(),
                    enabled: true,
                    trigger: crate::gestures::Trigger::EdgeSlide {
                        edge: crate::gestures::Edge::Right,
                    },
                    action_id: "media.volume".to_string(),
                    sensitivity: 1.0,
                },
            ],
        }
    }

    /// Explicit application bindings override matching global triggers, including disabled ones.
    pub fn for_application(profiles: &[Profile], selected: &Profile, process: &str) -> Profile {
        let Some(matched) = profiles.iter().find(|p| !p.is_global && p.enabled &&
            p.app_matchers.iter().any(|name| !process.is_empty() && name.trim().eq_ignore_ascii_case(process)))
        else {
            if !selected.app_matchers.is_empty() || !selected.enabled {
                if let Some(global) = profiles.iter().find(|p| p.is_global && p.enabled) {
                    return global.clone();
                }
            }
            return selected.clone();
        };
        let mut result = matched.clone();
        if let Some(global) = profiles.iter().find(|p| p.is_global && p.enabled) {
            result.bindings.extend(global.bindings.iter().filter(|b|
                !matched.bindings.iter().any(|v| v.trigger == b.trigger)).cloned());
            for (id, template) in &global.draw_templates {
                result.draw_templates.entry(id.clone()).or_insert_with(|| template.clone());
            }
        }
        result
    }

    pub fn sample_actions() -> Vec<Action> {
        vec![
            Action::key_combo("media.play_pause", "Play / Pause", "MEDIA_PLAY_PAUSE", "media"),
            Action::key_combo("media.next", "Next Track", "MEDIA_NEXT", "media"),
            Action::key_combo("media.prev", "Previous Track", "MEDIA_PREV", "media"),
            Action::key_combo("window.task_view", "Task View", "WIN+TAB", "windows"),
            Action::key_combo("window.show_desktop", "Show Desktop", "WIN+D", "windows"),
            Action::key_combo("screen.snip", "Screenshot (Snip)", "WIN+SHIFT+S", "system"),
            Action::key_combo("system.lock", "Lock PC", "WIN+L", "system"),
        ]
    }
}
