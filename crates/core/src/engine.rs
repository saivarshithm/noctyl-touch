use serde::{Deserialize, Serialize};

use crate::{
    actions::Action,
    gestures::{Binding, Corner, Edge, Trigger},
    input::{ContactPhase, TouchContact, TouchFrame},
    profile::Profile,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineMode {
    Disabled,
    Idle,
    Armed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineEvent {
    ModeChanged {
        mode: EngineMode,
    },
    EdgeSlide {
        binding_id: String,
        action_id: String,
        edge: Edge,
        value: f32,
        delta: f32,
    },
    Tap {
        binding_id: String,
        action_id: String,
        trigger: Trigger,
    },
    DrawRecognized {
        binding_id: String,
        action_id: String,
        gesture_id: String,
        score: f32,
    },
    ActionFired { gesture: Box<EngineEvent> },
    ProfileChanged { profile_id: String },
    Debug {
        message: String,
    },
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub edge_margin: f32,
    pub corner_size: f32,
    pub top_zone_height: f32,
    pub min_slide_delta: f32,
    /// Maximum tap duration in milliseconds; longer presses are ignored.
    pub max_tap_ms: u64,
    /// Minimum travel (normalized) required to lock an edge slide.
    pub slide_lock_distance: f32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            edge_margin: 0.06,
            corner_size: 0.12,
            top_zone_height: 0.16,
            min_slide_delta: 0.004,
            max_tap_ms: 450,
            slide_lock_distance: 0.03,
        }
    }
}

#[derive(Debug, Clone)]
struct ActiveContact {
    id: u32,
    start_x: f32,
    start_y: f32,
    last_x: f32,
    last_y: f32,
    start_t_ms: u64,
    last_t_ms: u64,
    path: Vec<(f32, f32)>,
    locked_trigger: Option<Trigger>,
    pending_delta: f32,
    emitted_at: Option<u64>,
}

impl ActiveContact {
    fn new(contact: TouchContact, t_ms: u64) -> Self {
        Self {
            id: contact.id,
            start_x: contact.x,
            start_y: contact.y,
            last_x: contact.x,
            last_y: contact.y,
            start_t_ms: t_ms,
            last_t_ms: t_ms,
            path: vec![(contact.x, contact.y)],
            locked_trigger: None,
            pending_delta: 0.0,
            emitted_at: None,
        }
    }

    fn update(&mut self, contact: TouchContact, t_ms: u64) {
        self.last_x = contact.x;
        self.last_y = contact.y;
        self.last_t_ms = t_ms;
        self.path.push((contact.x, contact.y));
    }
}

#[derive(Debug, Clone)]
pub struct GestureEngine {
    mode: EngineMode,
    cfg: EngineConfig,
    profile: Profile,
    actions: Vec<Action>,
    active: Option<ActiveContact>,
}

impl GestureEngine {
    pub fn new(profile: Profile, actions: Vec<Action>) -> Self {
        Self {
            mode: EngineMode::Idle,
            cfg: EngineConfig::default(),
            profile,
            actions,
            active: None,
        }
    }

    pub fn with_config(mut self, cfg: EngineConfig) -> Self {
        self.cfg = cfg;
        self
    }

    pub fn mode(&self) -> EngineMode {
        self.mode
    }

    pub fn set_enabled(&mut self, enabled: bool) -> Option<EngineEvent> {
        let next = if enabled { EngineMode::Idle } else { EngineMode::Disabled };
        if next == self.mode {
            return None;
        }
        self.mode = next;
        self.active = None;
        Some(EngineEvent::ModeChanged { mode: self.mode })
    }

    pub fn set_armed(&mut self, armed: bool) -> Option<EngineEvent> {
        if self.mode == EngineMode::Disabled {
            return None;
        }
        let next = if armed { EngineMode::Armed } else { EngineMode::Idle };
        if next == self.mode {
            return None;
        }
        self.mode = next;
        self.active = None;
        Some(EngineEvent::ModeChanged { mode: self.mode })
    }

    pub fn cancel_contact(&mut self) { self.active = None; }

    pub fn set_profile(&mut self, profile: Profile) {
        self.profile = profile;
        self.active = None;
    }

    /// Feed one normalized HID touch frame. Returns zero or more actions to execute.
    pub fn process_frame(&mut self, frame: &TouchFrame) -> Vec<EngineEvent> {
        if self.mode != EngineMode::Armed {
            return Vec::new();
        }

        let mut out = Vec::new();

        // Multi-touch (palm / two-finger scroll) cancels any in-flight gesture.
        if frame.active_count() > 1 {
            self.active = None;
            return out;
        }

        let Some(contact) = frame.primary().copied() else {
            // Some PTP devices signal lift with a zero-contact report.
            if let Some(active) = self.active.take() {
                self.finish_stroke(active, frame.t_ms, &mut out);
            }
            return out;
        };

        if contact.phase == ContactPhase::Up {
            self.finish_contact(&contact, frame.t_ms, &mut out);
            return out;
        }

        // Down and Move are handled identically: repeated Down reports for the
        // same contact ID (common in PTP HID streams) must not reset the stroke.
        if self.active.as_ref().map(|a| a.id) != Some(contact.id) {
            self.active = Some(ActiveContact::new(contact, frame.t_ms));
        }
        let mut active = self.active.take().expect("active contact exists");
        let (prev_x, prev_y) = (active.last_x, active.last_y);
        active.update(contact, frame.t_ms);

        if active.locked_trigger.is_none() {
            active.locked_trigger = self.detect_edge(&active);
        }

        if let Some(Trigger::EdgeSlide { edge }) = active.locked_trigger.clone() {
            if let Some(binding) = self.find_binding(&Trigger::EdgeSlide { edge }) {
                let (value, delta) =
                    edge_value_delta(edge, prev_x, prev_y, contact.x, contact.y);
                let continuous = matches!(binding.action_id.as_str(), "media.volume" | "system.brightness");
                active.pending_delta += delta;
                // Preserve sub-step movement on high-rate pads. Shortcuts fire once per stroke.
                let interval = match binding.action_id.as_str() {
                    "system.brightness" => 75,
                    "media.volume" => 24,
                    _ => 0,
                };
                let ready = active.emitted_at.is_none_or(|t| frame.t_ms.saturating_sub(t) >= interval);
                if ready && (active.emitted_at.is_none() || (continuous && active.pending_delta.abs() >= self.cfg.min_slide_delta.max(0.01))) {
                    active.emitted_at = Some(frame.t_ms);
                    let delta = std::mem::take(&mut active.pending_delta);
                    out.push(EngineEvent::EdgeSlide {
                        binding_id: binding.id.clone(),
                        action_id: binding.action_id.clone(),
                        edge,
                        value: (value * binding.sensitivity).clamp(0.0, 1.0),
                        delta,
                    });
                }
            }
        }

        self.active = Some(active);
        out
    }

    fn finish_contact(&mut self, contact: &TouchContact, t_ms: u64, out: &mut Vec<EngineEvent>) {
        if self.active.as_ref().is_none_or(|active| contact.id != active.id) {
            return;
        }
        let Some(mut finished) = self.active.take() else { return; };
        finished.update(*contact, t_ms);

        self.finish_stroke(finished, t_ms, out);
    }

    fn finish_stroke(&self, mut finished: ActiveContact, t_ms: u64, out: &mut Vec<EngineEvent>) {
        if finished.locked_trigger.is_none() {
            finished.locked_trigger = self.detect_edge(&finished).or_else(|| self.detect_tap(&finished));
        }

        match finished.locked_trigger.clone() {
            Some(Trigger::EdgeSlide { .. }) => {
                // Already emitted during move; no tap on release.
            }
            Some(trigger @ Trigger::TopZoneTap { .. })
            | Some(trigger @ Trigger::CornerTap { .. }) => {
                let held_ms = t_ms.saturating_sub(finished.start_t_ms);
                if held_ms <= self.cfg.max_tap_ms {
                    if let Some(binding) = self.find_binding(&trigger) {
                        out.push(EngineEvent::Tap {
                            binding_id: binding.id.clone(),
                            action_id: binding.action_id.clone(),
                            trigger,
                        });
                    }
                }
            }
            Some(Trigger::DrawStroke { .. }) | None => {
                if let Some(ev) = self.finish_draw(finished) {
                    out.push(ev);
                }
            }
        }
    }

    fn detect_edge(&self, active: &ActiveContact) -> Option<Trigger> {
        let dx = active.last_x - active.start_x;
        let dy = active.last_y - active.start_y;
        let vertical = dy.abs() >= dx.abs();

        // Edge slide takes priority when movement starts near an edge.
        if vertical && dy.abs() > self.cfg.slide_lock_distance {
            if active.start_x <= self.cfg.edge_margin {
                return Some(Trigger::EdgeSlide { edge: Edge::Left });
            }
            if active.start_x >= 1.0 - self.cfg.edge_margin {
                return Some(Trigger::EdgeSlide { edge: Edge::Right });
            }
        } else if !vertical && dx.abs() > self.cfg.slide_lock_distance {
            if active.start_y <= self.cfg.edge_margin {
                return Some(Trigger::EdgeSlide { edge: Edge::Top });
            }
            if active.start_y >= 1.0 - self.cfg.edge_margin {
                return Some(Trigger::EdgeSlide { edge: Edge::Bottom });
            }
        }

        None
    }

    fn detect_tap(&self, active: &ActiveContact) -> Option<Trigger> {
        if active.path.iter().all(|&(x, y)| (x-active.start_x).abs().max((y-active.start_y).abs()) <= 0.04) {
            if let Some(corner) = self.corner_for(active.start_x, active.start_y) {
                return Some(Trigger::CornerTap { corner });
            }
            if active.start_y <= self.cfg.top_zone_height {
                return self.profile.bindings.iter().find_map(|binding| {
                    if let Trigger::TopZoneTap { zone_index, zones } = binding.trigger {
                        if binding.enabled && (1..=8).contains(&zones)
                            && (active.start_x * zones as f32).floor() as u8 == zone_index
                        {
                            return Some(binding.trigger.clone());
                        }
                    }
                    None
                });
            }
        }
        None
    }

    fn corner_for(&self, x: f32, y: f32) -> Option<Corner> {
        let s = self.cfg.corner_size;
        match (x <= s, x >= 1.0 - s, y <= s, y >= 1.0 - s) {
            (true, _, true, _) => Some(Corner::TopLeft),
            (_, true, true, _) => Some(Corner::TopRight),
            (true, _, _, true) => Some(Corner::BottomLeft),
            (_, true, _, true) => Some(Corner::BottomRight),
            _ => None,
        }
    }

    fn find_binding(&self, trigger: &Trigger) -> Option<&Binding> {
        self.profile
            .bindings
            .iter()
            .find(|b| b.enabled && trigger_matches(&b.trigger, trigger))
    }

    fn finish_draw(&self, active: ActiveContact) -> Option<EngineEvent> {
        if active.path.len() < 4 || !active.path.iter().any(|&(x,y)|
            (x-active.start_x).abs().max((y-active.start_y).abs()) > 0.04) {
            return None;
        }
        if matches!(
            active.locked_trigger,
            Some(Trigger::EdgeSlide { .. })
                | Some(Trigger::TopZoneTap { .. })
                | Some(Trigger::CornerTap { .. })
        ) {
            return None;
        }
        let normalized = normalize_path(&active.path, 32);
        let mut by_distance = None;
        let mut best: Option<(&Binding, f32)> = None;
        for b in &self.profile.bindings {
            if !b.enabled {
                continue;
            }
            let Trigger::DrawStroke { gesture_id } = &b.trigger else { continue; };
            let score = if let Some(points) = self.profile.draw_templates.get(gesture_id) {
                if !valid_template(points) { continue; }
                let path = by_distance.get_or_insert_with(|| sample_by_distance(&active.path));
                path_similarity(path, &sample_by_distance(points))
            } else if let Some(template) = builtin_template(gesture_id) {
                // Retain the original templates for users accustomed to retracing strokes.
                let path = by_distance.get_or_insert_with(|| sample_by_distance(&active.path));
                let single = match gesture_id.as_str() {
                    "v" => path_similarity(path, &sample_by_distance(&[(0.,0.),(0.5,1.),(1.,0.)])),
                    "z" => path_similarity(path, &sample_by_distance(&[(0.,0.),(1.,0.),(0.,1.),(1.,1.)])),
                    "circle" | "o" => circle_score(path),
                    _ => 0.0,
                };
                single.max(path_similarity(&normalized, template))
            } else { continue; };
            if score >= 0.72 && best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((b, score));
            }
        }
        let (binding, score) = best?;
        let gesture_id = match &binding.trigger {
            Trigger::DrawStroke { gesture_id } => gesture_id.clone(),
            _ => return None,
        };
        Some(EngineEvent::DrawRecognized {
            binding_id: binding.id.clone(),
            action_id: binding.action_id.clone(),
            gesture_id,
            score,
        })
    }

    pub fn actions(&self) -> &[Action] {
        &self.actions
    }
}

fn trigger_matches(binding: &Trigger, candidate: &Trigger) -> bool {
    match (binding, candidate) {
        (Trigger::EdgeSlide { edge: a }, Trigger::EdgeSlide { edge: b }) => a == b,
        (Trigger::CornerTap { corner: a }, Trigger::CornerTap { corner: b }) => a == b,
        (
            Trigger::TopZoneTap {
                zone_index: a,
                zones: az,
            },
            Trigger::TopZoneTap {
                zone_index: b,
                zones: bz,
            },
        ) => a == b && az == bz,
        (Trigger::DrawStroke { gesture_id: a }, Trigger::DrawStroke { gesture_id: b }) => a == b,
        _ => false,
    }
}

/// Returns `(normalized_position, incremental_delta)` for the slide.
/// `delta` is per-frame movement so downstream actions (e.g. volume) stay smooth.
fn edge_value_delta(edge: Edge, prev_x: f32, prev_y: f32, x: f32, y: f32) -> (f32, f32) {
    match edge {
        Edge::Left | Edge::Right => {
            let value = 1.0 - y.clamp(0.0, 1.0); // up = higher
            let delta = (prev_y - y).clamp(-1.0, 1.0);
            (value, delta)
        }
        Edge::Top | Edge::Bottom => {
            let value = x.clamp(0.0, 1.0); // right = higher
            let delta = (x - prev_x).clamp(-1.0, 1.0);
            (value, delta)
        }
    }
}

pub fn valid_template(points: &[(f32, f32)]) -> bool {
    (4..=512).contains(&points.len()) && points.iter().all(|(x, y)|
        (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        && points.iter().any(|&(x,y)| (x-points[0].0).abs().max((y-points[0].1).abs()) >= 0.04)
}

// Compare trained strokes at equal distances along the trace, independent of input rate.
fn sample_by_distance(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut cumulative = vec![0.0];
    for pair in points.windows(2) {
        let length = (pair[1].0-pair[0].0).hypot(pair[1].1-pair[0].1);
        cumulative.push(cumulative.last().copied().unwrap_or_default() + length);
    }
    let total = cumulative.last().copied().unwrap_or_default();
    if total <= f32::EPSILON { return Vec::new(); }
    let samples: Vec<_> = (0..32).map(|i| {
        let distance = total * (i as f32 / 31.0);
        let end = cumulative.partition_point(|v| *v < distance).clamp(1, points.len()-1);
        let span = cumulative[end]-cumulative[end-1];
        let t = if span > 0.0 { (distance-cumulative[end-1])/span } else { 0.0 };
        let (x,y) = points[end-1];
        (x + t*(points[end].0-x), y + t*(points[end].1-y))
    }).collect();
    normalize_path(&samples, 32)
}

fn normalize_path(points: &[(f32, f32)], target: usize) -> Vec<(f32, f32)> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut min_x = 1.0f32;
    let mut max_x = 0.0f32;
    let mut min_y = 1.0f32;
    let mut max_y = 0.0f32;
    for &(x, y) in points {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let w = (max_x - min_x).max(0.001);
    let h = (max_y - min_y).max(0.001);
    let scaled: Vec<(f32, f32)> = points
        .iter()
        .map(|&(x, y)| ((x - min_x) / w, (y - min_y) / h))
        .collect();
    if scaled.len() == 1 {
        return vec![scaled[0]; target];
    }
    let mut out = Vec::with_capacity(target);
    for i in 0..target {
        let t = i as f32 / (target.saturating_sub(1).max(1)) as f32;
        let pos = t * (scaled.len() - 1) as f32;
        let idx = pos.floor() as usize;
        let frac = pos - idx as f32;
        let a = scaled[idx];
        let b = scaled[(idx + 1).min(scaled.len() - 1)];
        out.push((a.0 + (b.0 - a.0) * frac, a.1 + (b.1 - a.1) * frac));
    }
    out
}

fn path_similarity(a: &[(f32, f32)], b: &[(f32, f32)]) -> f32 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mut dist = 0.0f32;
    for i in 0..n {
        let dx = a[i].0 - b[i].0;
        let dy = a[i].1 - b[i].1;
        dist += (dx * dx + dy * dy).sqrt();
    }
    let avg = dist / n as f32;
    (1.0 - (avg / 0.8)).clamp(0.0, 1.0)
}

fn circle_score(path: &[(f32, f32)]) -> f32 {
    let (Some(&(x,y)), Some(&(end_x,end_y))) = (path.first(), path.last()) else {
        return 0.0;
    };
    if (end_x-x).hypot(end_y-y) > 0.25 { return 0.0; }
    let start = (y-0.5).atan2(x-0.5);
    let mut best = 0.0_f32;
    for direction in [-1.0, 1.0] {
        let circle: Vec<_> = (0..path.len()).map(|i| {
            let angle = start + direction * std::f32::consts::TAU * i as f32 / (path.len()-1) as f32;
            (0.5 + 0.5 * angle.cos(), 0.5 + 0.5 * angle.sin())
        }).collect();
        best = best.max(path_similarity(path, &circle));
    }
    best
}

fn builtin_template(id: &str) -> Option<&'static [(f32, f32)]> {
    match id {
        "circle" | "o" => Some(&CIRCLE_TEMPLATE),
        "z" => Some(&Z_TEMPLATE),
        "v" => Some(&V_TEMPLATE),
        _ => None,
    }
}

const CIRCLE_TEMPLATE: [(f32, f32); 32] = [
    (0.8, 0.5), (0.78, 0.35), (0.7, 0.22), (0.58, 0.12), (0.42, 0.1), (0.28, 0.16),
    (0.18, 0.28), (0.12, 0.44), (0.12, 0.6), (0.18, 0.74), (0.3, 0.86), (0.46, 0.92),
    (0.62, 0.9), (0.76, 0.8), (0.86, 0.66), (0.9, 0.5), (0.86, 0.34), (0.76, 0.2),
    (0.62, 0.1), (0.46, 0.08), (0.3, 0.14), (0.18, 0.26), (0.12, 0.42), (0.12, 0.58),
    (0.18, 0.72), (0.3, 0.84), (0.46, 0.9), (0.62, 0.88), (0.76, 0.78), (0.86, 0.64),
    (0.9, 0.5), (0.86, 0.36),
];
const Z_TEMPLATE: [(f32, f32); 32] = [
    (0.05, 0.1), (0.15, 0.1), (0.25, 0.1), (0.35, 0.1), (0.45, 0.1), (0.55, 0.1),
    (0.65, 0.1), (0.75, 0.1), (0.85, 0.1), (0.95, 0.1), (0.86, 0.2), (0.76, 0.3),
    (0.66, 0.4), (0.56, 0.5), (0.46, 0.6), (0.36, 0.7), (0.26, 0.8), (0.16, 0.9),
    (0.06, 0.95), (0.1, 0.9), (0.2, 0.9), (0.3, 0.9), (0.4, 0.9), (0.5, 0.9),
    (0.6, 0.9), (0.7, 0.9), (0.8, 0.9), (0.9, 0.9), (0.95, 0.9), (0.95, 0.9),
    (0.95, 0.9), (0.95, 0.9),
];
const V_TEMPLATE: [(f32, f32); 32] = [
    (0.05, 0.05), (0.1, 0.15), (0.15, 0.25), (0.2, 0.35), (0.25, 0.45), (0.3, 0.55),
    (0.35, 0.65), (0.4, 0.75), (0.45, 0.85), (0.5, 0.95), (0.55, 0.85), (0.6, 0.75),
    (0.65, 0.65), (0.7, 0.55), (0.75, 0.45), (0.8, 0.35), (0.85, 0.25), (0.9, 0.15),
    (0.95, 0.05), (0.95, 0.08), (0.9, 0.18), (0.85, 0.28), (0.8, 0.38), (0.75, 0.48),
    (0.7, 0.58), (0.65, 0.68), (0.6, 0.78), (0.55, 0.88), (0.5, 0.95), (0.45, 0.85),
    (0.4, 0.75), (0.35, 0.65),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(id: u32, phase: ContactPhase, x: f32, y: f32) -> TouchContact {
        TouchContact {
            id,
            x,
            y,
            phase,
            tip: true,
            confidence: true,
            width: None,
            height: None,
        }
    }

    fn frame(t: u64, phase: ContactPhase, x: f32, y: f32) -> TouchFrame {
        TouchFrame {
            contacts: vec![contact(1, phase, x, y)],
            t_ms: t,
            scan_time: None,
            device_id: None,
        }
    }

    fn armed(profile: Profile) -> GestureEngine {
        let mut engine = GestureEngine::new(profile, vec![]);
        engine.set_enabled(true);
        engine.set_armed(true);
        engine
    }

    #[test]
    fn edge_slide_right_emits_continuous_volume_events() {
        let mut engine = armed(Profile::global_default());
        // Repeated Down frames (typical PTP HID stream) must not reset the stroke.
        let _ = engine.process_frame(&frame(0, ContactPhase::Down, 0.98, 0.80));
        let _ = engine.process_frame(&frame(8, ContactPhase::Down, 0.98, 0.70));
        let first = engine.process_frame(&frame(32, ContactPhase::Down, 0.98, 0.60));
        let second = engine.process_frame(&frame(56, ContactPhase::Down, 0.98, 0.40));
        assert!(first.iter().any(|e| matches!(
            e,
            EngineEvent::EdgeSlide {
                edge: Edge::Right,
                ..
            }
        )));
        // Deltas are incremental per frame, so upward slide emits positive steps.
        assert!(first
            .iter()
            .chain(second.iter())
            .any(|e| matches!(e, EngineEvent::EdgeSlide { delta, .. } if *delta > 0.0)));
        assert!(second.iter().all(|e| matches!(
            e,
            EngineEvent::EdgeSlide { value, .. } if *value > 0.5
        )));
        let release = engine.process_frame(&frame(64, ContactPhase::Up, 0.98, 0.40));
        assert!(!release.iter().any(|e| matches!(e, EngineEvent::Tap { .. })));
    }

    #[test]
    fn corner_tap_emits_tap_event() {
        let mut profile = Profile::global_default();
        profile.bindings.push(Binding {
            id: "corner-tr".into(),
            enabled: true,
            trigger: Trigger::CornerTap {
                corner: Corner::TopRight,
            },
            action_id: "screen.snip".into(),
            sensitivity: 1.0,
        });
        let mut engine = armed(profile);
        let _ = engine.process_frame(&frame(0, ContactPhase::Down, 0.96, 0.04));
        let evs = engine.process_frame(&frame(30, ContactPhase::Up, 0.96, 0.04));
        assert!(evs.iter().any(|e| matches!(
            e,
            EngineEvent::Tap {
                trigger: Trigger::CornerTap {
                    corner: Corner::TopRight
                },
                ..
            }
        )));
    }

    #[test]
    fn long_press_is_not_a_tap() {
        let mut profile = Profile::global_default();
        profile.bindings.push(Binding {
            id: "corner-tr".into(),
            enabled: true,
            trigger: Trigger::CornerTap {
                corner: Corner::TopRight,
            },
            action_id: "screen.snip".into(),
            sensitivity: 1.0,
        });
        let mut engine = armed(profile);
        let _ = engine.process_frame(&frame(0, ContactPhase::Down, 0.96, 0.04));
        let evs = engine.process_frame(&frame(900, ContactPhase::Up, 0.96, 0.04));
        assert!(!evs.iter().any(|e| matches!(e, EngineEvent::Tap { .. })));
    }

    #[test]
    fn multi_touch_cancels_gesture() {
        let mut engine = armed(Profile::global_default());
        let _ = engine.process_frame(&frame(0, ContactPhase::Down, 0.98, 0.70));
        let mut two = TouchFrame::new(8);
        two.contacts.push(contact(1, ContactPhase::Down, 0.98, 0.60));
        two.contacts.push(contact(2, ContactPhase::Down, 0.40, 0.40));
        let evs = engine.process_frame(&two);
        assert!(evs.is_empty());
        assert!(engine.active.is_none());
    }

    #[test]
    fn disabled_engine_ignores_frames() {
        let mut engine = armed(Profile::global_default());
        engine.set_enabled(false);
        let evs = engine.process_frame(&frame(0, ContactPhase::Down, 0.98, 0.70));
        assert!(evs.is_empty());
    }

    #[test]
    fn disarm_clears_active_contact() {
        let mut engine = armed(Profile::global_default());
        let _ = engine.process_frame(&frame(0, ContactPhase::Down, 0.98, 0.70));
        engine.set_armed(false);
        assert!(engine.active.is_none());
        let evs = engine.process_frame(&frame(16, ContactPhase::Down, 0.98, 0.40));
        assert!(evs.is_empty());
    }

    #[test]
    fn draw_v_recognizes_template() {
        let mut profile = Profile::global_default();
        profile.bindings.push(Binding {
            id: "draw-v".into(),
            enabled: true,
            trigger: Trigger::DrawStroke {
                gesture_id: "v".into(),
            },
            action_id: "window.task_view".into(),
            sensitivity: 1.0,
        });
        let mut engine = armed(profile);
        let _ = engine.process_frame(&frame(0, ContactPhase::Down, 0.40, 0.40));
        for (i, (x, y)) in V_TEMPLATE.iter().enumerate() {
            let _ = engine.process_frame(&frame((i as u64 + 1) * 10, ContactPhase::Down, *x, *y));
        }
        let evs = engine.process_frame(&frame(400, ContactPhase::Up, 0.35, 0.65));
        assert!(evs.iter().any(|e| matches!(
            e,
            EngineEvent::DrawRecognized {
                gesture_id,
                ..
            } if gesture_id == "v"
        )));
    }
}
