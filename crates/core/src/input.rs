use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContactPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct TouchContact {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub phase: ContactPhase,
    pub tip: bool,
    pub confidence: bool,
    pub width: Option<f32>,
    pub height: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TouchFrame {
    pub contacts: Vec<TouchContact>,
    /// Monotonic timestamp in milliseconds.
    pub t_ms: u64,
    pub scan_time: Option<u32>,
    pub device_id: Option<String>,
}

impl TouchFrame {
    pub fn new(t_ms: u64) -> Self {
        Self {
            contacts: Vec::new(),
            t_ms,
            scan_time: None,
            device_id: None,
        }
    }

    pub fn primary(&self) -> Option<&TouchContact> {
        self.contacts
            .iter()
            .find(|c| c.tip)
            .or_else(|| self.contacts.first())
    }

    pub fn active_count(&self) -> usize {
        self.contacts.iter().filter(|c| c.tip).count()
    }
}
