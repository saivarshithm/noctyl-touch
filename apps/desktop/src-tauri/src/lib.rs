//! Noctyl Touch desktop backend.
//!
//! Exposes the internal Tauri command API defined in `docs/plans/API-CONTRACT.md`
//! and bridges Windows Precision Touchpad Raw Input events to the dashboard.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use noctyl_core::{
    actions::Action,
    gestures::Binding,
    AppConfig, EngineEvent, EngineMode, Profile,
};
use noctyl_platform_windows::actions::execute_action;
use noctyl_platform_windows::{
    probe_device, start_runtime, DeviceStatus, RuntimeHandle, RuntimeOptions,
};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, LogicalPosition, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    fn not_found(what: &str) -> Self {
        Self {
            code: "not_found".into(),
            message: format!("{} not found", what),
        }
    }
    fn validation(message: &str) -> Self {
        Self {
            code: "validation_error".into(),
            message: message.into(),
        }
    }
    fn io(err: std::io::Error) -> Self {
        Self {
            code: "io_error".into(),
            message: err.to_string(),
        }
    }
}

impl From<std::io::Error> for ApiError {
    fn from(err: std::io::Error) -> Self {
        Self::io(err)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DeviceCapabilities {
    pub precision_touchpad: bool,
    pub raw_input_hid: bool,
    pub activation_key: String,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EngineState {
    pub enabled: bool,
    pub armed: bool,
    pub mode: String,
    pub paused_until_ms: Option<u64>,
    pub device_supported: bool,
    pub device_name: String,
    pub active_profile_id: String,
    pub activation_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub is_global: bool,
    pub enabled: bool,
    pub binding_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ActionDefinition {
    pub id: String,
    pub label: String,
    pub category: String,
    pub payload: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StatsSummary {
    pub gestures_today: u64,
    pub total_events: u64,
    pub most_used_action: String,
    pub top_action_count: u64,
    #[serde(default)]
    pub action_counts: HashMap<String, u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConfigPatch {
    pub enabled: Option<bool>,
    pub activation_key: Option<String>,
    pub low_resource_mode: Option<bool>,
    pub overlay_enabled: Option<bool>,
    pub overlay_position: Option<String>,
    pub overlay_duration_ms: Option<u16>,
    pub telemetry_enabled: Option<bool>,
    pub local_api_enabled: Option<bool>,
}

struct Inner {
    config: AppConfig,
    active_profile_id: String,
    stats: StatsSummary,
    runtime: Option<RuntimeHandle>,
    device: DeviceStatus,
    last_armed: bool,
    paused_until_ms: Option<u64>,
    test_session: Option<String>,
    app_handle: Option<tauri::AppHandle>,
}

pub struct AppState {
    inner: Arc<Mutex<Inner>>,
    hud_seq: Arc<AtomicU64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("Noctyl Touch").join("config.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("noctyl-touch")
            .join("config.json");
    }
    std::env::temp_dir().join("noctyl-touch-config.json")
}

fn load_config() -> AppConfig {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<AppConfig>(&s).ok())
        .unwrap_or_else(AppConfig::default)
}

fn persist_config(config: &AppConfig) -> Result<PathBuf, ApiError> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| ApiError::validation(&format!("config serialization failed: {e}")))?;
    std::fs::write(&path, json)?;
    Ok(path)
}

impl AppState {
    pub fn new() -> Self {
        let mut config = load_config();
        if config.profiles.is_empty() {
            config.profiles.push(Profile::global_default());
        }
        let active_profile_id = config.profiles[0].id.clone();
        let device = probe_device();
        Self {
            inner: Arc::new(Mutex::new(Inner {
                config,
                active_profile_id,
                stats: StatsSummary::default(),
                runtime: None,
                device,
                last_armed: false,
                paused_until_ms: None,
                test_session: None,
                app_handle: None,
            })),
            hud_seq: Arc::new(AtomicU64::new(0)),
        }
    }

    fn shared(&self) -> Arc<Mutex<Inner>> {
        self.inner.clone()
    }

    fn show_hud(&self, label: &str, duration_ms: u16) {
        let inner = match self.inner.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        let Some(app) = inner.app_handle.clone() else { return };
        drop(inner);

        let seq = self.hud_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let payload = serde_json::json!({ "label": label, "seq": seq });
        if let Some(hud) = app.get_webview_window("hud") {
            let monitor = app
                .get_webview_window("main")
                .and_then(|w| w.current_monitor().ok().flatten())
                .or_else(|| app.primary_monitor().ok().flatten());
            if let Some(monitor) = monitor {
                let work = monitor.work_area();
                let pos = LogicalPosition::new(
                    work.position.x as f64 + work.size.width as f64 - 274.0,
                    work.position.y as f64 + work.size.height as f64 - 90.0,
                );
                let _ = hud.set_position(pos);
            }
            let _ = hud.emit("noctyl://hud-update", &payload);
            let _ = hud.show();
        }
        let _ = app.emit("noctyl://hud-update", &payload);

        let seq_now = self.hud_seq.clone();
        std::thread::Builder::new()
            .name("noctyl-hud-hide".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(duration_ms.max(400) as u64));
                if seq_now.load(Ordering::Relaxed) == seq {
                    if let Some(hud) = app.get_webview_window("hud") {
                        let _ = hud.hide();
                    }
                }
            })
            .ok();
    }

    fn active_profile(config: &AppConfig, id: &str) -> Profile {
        config
            .profiles
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .unwrap_or_else(Profile::global_default)
    }

    fn sync_runtime(&self, inner: &mut Inner) {
        if let Some(rt) = &inner.runtime {
            rt.set_enabled(inner.config.engine.enabled);
            rt.set_activation_key(&inner.config.engine.activation_key);
            rt.set_profile(Self::active_profile(&inner.config, &inner.active_profile_id));
        }
    }

    fn build_state(inner: &Inner) -> EngineState {
        let mode = if !inner.config.engine.enabled {
            EngineMode::Disabled
        } else if inner.last_armed {
            EngineMode::Armed
        } else {
            EngineMode::Idle
        };
        EngineState {
            enabled: inner.config.engine.enabled,
            armed: inner.last_armed && inner.config.engine.enabled,
            mode: match mode {
                EngineMode::Disabled => "disabled",
                EngineMode::Idle => "idle",
                EngineMode::Armed => "armed",
            }
            .into(),
            paused_until_ms: inner.paused_until_ms.filter(|t| *t > now_ms()),
            device_supported: inner.device.supported,
            device_name: inner.device.name.clone(),
            active_profile_id: inner.active_profile_id.clone(),
            activation_key: inner.config.engine.activation_key.clone(),
        }
    }

    fn engine_state(&self, inner: &Inner) -> EngineState {
        Self::build_state(inner)
    }

    fn emit_state(&self, inner: &Inner) {
        if let Some(app) = &inner.app_handle {
            let _ = app.emit("noctyl://engine-state", self.engine_state(inner));
        }
    }

    fn record_event(&self, event: &EngineEvent) {
        let mut inner = self.inner.lock().expect("state mutex poisoned");
        if let EngineEvent::ModeChanged { mode } = event {
            inner.last_armed = *mode == EngineMode::Armed;
            self.emit_state(&inner);
            return;
        }
        let action_id = match event {
            EngineEvent::EdgeSlide { action_id, .. }
            | EngineEvent::Tap { action_id, .. }
            | EngineEvent::DrawRecognized { action_id, .. } => Some(action_id.clone()),
            EngineEvent::Debug { .. } | EngineEvent::ModeChanged { .. } => None,
        };
        if let Some(id) = action_id {
            inner.stats.total_events += 1;
            *inner.stats.action_counts.entry(id.clone()).or_insert(0) += 1;
            let top = inner
                .stats
                .action_counts
                .iter()
                .max_by_key(|(_, v)| *v)
                .map(|(k, v)| (k.clone(), *v))
                .unwrap_or_default();
            inner.stats.most_used_action = top.0;
            inner.stats.top_action_count = top.1;
            inner.stats.gestures_today = inner.stats.total_events;
        }
        let app = inner.app_handle.clone();
        let overlay = inner.config.overlay.clone();
        drop(inner);
        if let Some(app) = app {
            let hud_label = match event {
                EngineEvent::EdgeSlide { action_id, value, .. } => {
                    Some(format!("{action_id} · {:.0}%", value * 100.0))
                }
                EngineEvent::Tap { action_id, .. } => Some(action_id.clone()),
                EngineEvent::DrawRecognized { gesture_id, .. } => Some(format!("draw · {gesture_id}")),
                _ => None,
            };
            if overlay.enabled {
                if let Some(label) = hud_label {
                    self.show_hud(&label, overlay.duration_ms);
                }
            }
            let _ = app.emit("noctyl://gesture-event", event);
            if let EngineEvent::EdgeSlide {
                binding_id,
                action_id,
                value,
                ..
            } = event
            {
                let payload = serde_json::json!({
                    "binding_id": binding_id,
                    "action_id": action_id,
                    "value": value,
                });
                let _ = app.emit("noctyl://action-fired", payload);
            } else if let EngineEvent::Tap {
                binding_id,
                action_id,
                trigger,
            } = event
            {
                let payload = serde_json::json!({
                    "binding_id": binding_id,
                    "action_id": action_id,
                    "trigger": trigger,
                });
                let _ = app.emit("noctyl://action-fired", payload);
            } else if let EngineEvent::DrawRecognized {
                binding_id,
                action_id,
                gesture_id,
                score,
            } = event
            {
                let payload = serde_json::json!({
                    "binding_id": binding_id,
                    "action_id": action_id,
                    "gesture_id": gesture_id,
                    "score": score,
                });
                let _ = app.emit("noctyl://action-fired", payload);
            }
        }
    }
}

fn start_input_runtime(state: &AppState, app_handle: tauri::AppHandle) -> Result<(), ApiError> {
    let (inner, profile, config) = {
        let mut inner = state.inner.lock().expect("state mutex poisoned");
        inner.app_handle = Some(app_handle.clone());
        let profile = AppState::active_profile(&inner.config, &inner.active_profile_id);
        let config = inner.config.clone();
        (inner, profile, config)
    };
    let supported = inner.device.supported;
    drop(inner);

    if !supported {
        let _ = app_handle.emit(
            "noctyl://device-changed",
            serde_json::json!({ "supported": false, "reason": "No Precision Touchpad detected" }),
        );
        return Ok(());
    }

    let (event_tx, event_rx) = std::sync::mpsc::channel::<EngineEvent>();
    let options = RuntimeOptions {
        profile: Some(profile),
        config: Some(config),
    };
    let runtime = match start_runtime(options, Some(event_tx)) {
        Ok(rt) => rt,
        Err(e) => {
            let mut inner = state.inner.lock().expect("state mutex poisoned");
            inner.device.notes = format!("Input runtime failed to start: {e}");
            return Err(ApiError::io(e));
        }
    };

    std::thread::Builder::new()
        .name("noctyl-event-bridge".into())
        .spawn(move || {
            while let Ok(event) = event_rx.recv() {
                let state = app_handle.state::<AppState>();
                state.record_event(&event);
            }
        })?;

    let mut inner = state.inner.lock().expect("state mutex poisoned");
    inner.runtime = Some(runtime);
    state.emit_state(&inner);
    Ok(())
}

// ---- Device commands ----

#[tauri::command]
fn device_get_status(state: State<'_, AppState>) -> Result<DeviceStatus, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    Ok(inner.device.clone())
}

#[tauri::command]
fn device_get_capabilities(state: State<'_, AppState>) -> Result<DeviceCapabilities, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    Ok(DeviceCapabilities {
        precision_touchpad: inner.device.supported,
        raw_input_hid: inner.device.supported,
        activation_key: inner.config.engine.activation_key.clone(),
        features: vec![
            "edge_slide".into(),
            "top_zones".into(),
            "corner_tap".into(),
            "draw_stroke".into(),
            "hold_to_activate".into(),
        ],
    })
}

// ---- Engine commands ----

#[tauri::command]
fn engine_get_state(state: State<'_, AppState>) -> Result<EngineState, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    Ok(state.engine_state(&inner))
}

#[tauri::command]
fn engine_set_enabled(enabled: bool, state: State<'_, AppState>) -> Result<EngineState, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    inner.config.engine.enabled = enabled;
    inner.paused_until_ms = None;
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    let result = state.engine_state(&inner);
    state.emit_state(&inner);
    Ok(result)
}

#[tauri::command]
fn engine_pause(
    duration_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<EngineState, ApiError> {
    let ms = duration_ms.unwrap_or(600_000);
    let until = now_ms().saturating_add(ms);
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    inner.config.engine.enabled = false;
    inner.paused_until_ms = Some(until);
    if let Some(rt) = &inner.runtime {
        rt.set_enabled(false);
    }
    let result = state.engine_state(&inner);
    state.emit_state(&inner);
    drop(inner);

    let shared = state.shared();
    std::thread::Builder::new()
        .name("noctyl-pause-timer".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            if let Ok(mut inner) = shared.lock() {
                if inner.paused_until_ms == Some(until) {
                    inner.paused_until_ms = None;
                    inner.config.engine.enabled = true;
                    let _ = persist_config(&inner.config);
                    if let Some(rt) = &inner.runtime {
                        rt.set_enabled(true);
                    }
                    if let Some(app) = &inner.app_handle {
                        let _ = app.emit("noctyl://engine-state", AppState::build_state(&inner));
                    }
                }
            }
        })?;
    Ok(result)
}

#[tauri::command]
fn engine_resume(state: State<'_, AppState>) -> Result<EngineState, ApiError> {
    engine_set_enabled(true, state)
}

// ---- Profile commands ----

#[tauri::command]
fn profiles_list(state: State<'_, AppState>) -> Result<Vec<ProfileSummary>, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    Ok(inner
        .config
        .profiles
        .iter()
        .map(|p| ProfileSummary {
            id: p.id.clone(),
            name: p.name.clone(),
            is_global: p.is_global,
            enabled: p.enabled,
            binding_count: p.bindings.len(),
        })
        .collect())
}

#[tauri::command]
fn profiles_get(profile_id: String, state: State<'_, AppState>) -> Result<Profile, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    inner
        .config
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .cloned()
        .ok_or_else(|| ApiError::not_found("Profile"))
}

#[tauri::command]
fn profiles_upsert(profile: Profile, state: State<'_, AppState>) -> Result<Profile, ApiError> {
    if profile.name.trim().is_empty() {
        return Err(ApiError::validation("Profile name is required"));
    }
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    if let Some(existing) = inner
        .config
        .profiles
        .iter_mut()
        .find(|p| p.id == profile.id)
    {
        *existing = profile.clone();
    } else {
        inner.config.profiles.push(profile.clone());
    }
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    Ok(profile)
}

#[tauri::command]
fn profiles_delete(profile_id: String, state: State<'_, AppState>) -> Result<serde_json::Value, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    let before = inner.config.profiles.len();
    inner.config.profiles.retain(|p| p.id != profile_id || p.is_global);
    let deleted = inner.config.profiles.len() < before;
    if deleted && inner.active_profile_id == profile_id {
        inner.active_profile_id = inner.config.profiles[0].id.clone();
    }
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    Ok(serde_json::json!({ "deleted": deleted }))
}

#[tauri::command]
fn profiles_set_active(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    if !inner.config.profiles.iter().any(|p| p.id == profile_id) {
        return Err(ApiError::not_found("Profile"));
    }
    inner.active_profile_id = profile_id.clone();
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    state.emit_state(&inner);
    Ok(serde_json::json!({ "active_profile_id": profile_id }))
}

// ---- Binding commands ----

#[tauri::command]
fn bindings_upsert(
    profile_id: String,
    binding: Binding,
    state: State<'_, AppState>,
) -> Result<Binding, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    let profile = inner
        .config
        .profiles
        .iter_mut()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| ApiError::not_found("Profile"))?;
    if let Some(existing) = profile.bindings.iter_mut().find(|b| b.id == binding.id) {
        *existing = binding.clone();
    } else {
        profile.bindings.push(binding.clone());
    }
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    Ok(binding)
}

#[tauri::command]
fn bindings_delete(
    profile_id: String,
    binding_id: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    let profile = inner
        .config
        .profiles
        .iter_mut()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| ApiError::not_found("Profile"))?;
    let before = profile.bindings.len();
    profile.bindings.retain(|b| b.id != binding_id);
    let deleted = profile.bindings.len() < before;
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    Ok(serde_json::json!({ "deleted": deleted }))
}

#[tauri::command]
fn gesture_test_start(
    profile_id: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    if !inner.config.profiles.iter().any(|p| p.id == profile_id) {
        return Err(ApiError::not_found("Profile"));
    }
    let session_id = format!("test-{}", now_ms());
    inner.test_session = Some(session_id.clone());
    inner.config.engine.enabled = true;
    state.sync_runtime(&mut inner);
    state.emit_state(&inner);
    Ok(serde_json::json!({ "session_id": session_id }))
}

#[tauri::command]
fn gesture_test_stop(state: State<'_, AppState>) -> Result<serde_json::Value, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    inner.test_session = None;
    let stopped = true;
    state.emit_state(&inner);
    Ok(serde_json::json!({ "stopped": stopped }))
}

// ---- Action commands ----

fn catalog() -> Vec<ActionDefinition> {
    Profile::sample_actions()
        .into_iter()
        .map(|a| ActionDefinition {
            id: a.id,
            label: a.label,
            category: a.category,
            payload: a.payload,
        })
        .collect()
}

#[tauri::command]
fn actions_catalog() -> Result<Vec<ActionDefinition>, ApiError> {
    Ok(catalog())
}

#[tauri::command]
fn actions_test_execute(action: Action) -> Result<serde_json::Value, ApiError> {
    let ok = execute_action(&action, None);
    Ok(serde_json::json!({ "ok": ok }))
}

// ---- Config / persistence commands ----

#[tauri::command]
fn config_get(state: State<'_, AppState>) -> Result<AppConfig, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    Ok(inner.config.clone())
}

#[tauri::command]
fn config_update(patch: ConfigPatch, state: State<'_, AppState>) -> Result<AppConfig, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    if let Some(v) = patch.enabled {
        inner.config.engine.enabled = v;
    }
    if let Some(v) = patch.activation_key {
        let normalized = match v.to_ascii_lowercase().as_str() {
            "rightctrl" | "rctrl" => "RightCtrl",
            "rightshift" | "rshift" => "RightShift",
            "rightalt" | "ralt" => "RightAlt",
            "leftctrl" | "lctrl" => "LeftCtrl",
            "leftshift" | "lshift" => "LeftShift",
            "leftalt" | "lalt" => "LeftAlt",
            other => return Err(ApiError::validation(&format!("unsupported activation key: {other}"))),
        };
        inner.config.engine.activation_key = normalized.into();
    }
    if let Some(v) = patch.low_resource_mode {
        inner.config.engine.low_resource_mode = v;
    }
    if let Some(v) = patch.overlay_enabled {
        inner.config.overlay.enabled = v;
    }
    if let Some(v) = patch.overlay_position {
        inner.config.overlay.position = v;
    }
    if let Some(v) = patch.overlay_duration_ms {
        inner.config.overlay.duration_ms = v;
    }
    if let Some(v) = patch.telemetry_enabled {
        inner.config.privacy.telemetry_enabled = v;
    }
    if let Some(v) = patch.local_api_enabled {
        inner.config.privacy.local_api_enabled = v;
    }
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    state.emit_state(&inner);
    Ok(inner.config.clone())
}

#[tauri::command]
fn config_export(path: Option<String>, state: State<'_, AppState>) -> Result<serde_json::Value, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    let target = path.map(PathBuf::from).unwrap_or_else(config_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&inner.config)
        .map_err(|e| ApiError::validation(&format!("export failed: {e}")))?;
    std::fs::write(&target, json)?;
    Ok(serde_json::json!({ "path": target.to_string_lossy() }))
}

#[tauri::command]
fn config_import(
    path: String,
    mode: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, ApiError> {
    let text = std::fs::read_to_string(&path)?;
    let imported: AppConfig =
        serde_json::from_str(&text).map_err(|e| ApiError::validation(&format!("invalid config JSON: {e}")))?;
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    if mode.as_deref() == Some("replace") {
        inner.config = imported;
    } else {
        inner.config.engine = imported.engine;
        inner.config.overlay = imported.overlay;
        for p in imported.profiles {
            if let Some(existing) = inner.config.profiles.iter_mut().find(|e| e.id == p.id) {
                *existing = p;
            } else {
                inner.config.profiles.push(p);
            }
        }
    }
    if !inner
        .config
        .profiles
        .iter()
        .any(|p| p.id == inner.active_profile_id)
    {
        inner.active_profile_id = inner.config.profiles[0].id.clone();
    }
    persist_config(&inner.config)?;
    state.sync_runtime(&mut inner);
    state.emit_state(&inner);
    Ok(serde_json::json!({ "ok": true }))
}

// ---- Stats commands ----

#[tauri::command]
fn stats_get_summary(state: State<'_, AppState>) -> Result<StatsSummary, ApiError> {
    let inner = state.inner.lock().expect("state mutex poisoned");
    Ok(inner.stats.clone())
}

#[tauri::command]
fn stats_reset(state: State<'_, AppState>) -> Result<serde_json::Value, ApiError> {
    let mut inner = state.inner.lock().expect("state mutex poisoned");
    inner.stats = StatsSummary::default();
    Ok(serde_json::json!({ "ok": true }))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .setup(|app| {
            let state = app.state::<AppState>();
            let handle = app.handle().clone();
            if let Err(e) = start_input_runtime(&state, handle) {
                eprintln!("[noctyl] input runtime unavailable: {}", e.message);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            device_get_status,
            device_get_capabilities,
            engine_get_state,
            engine_set_enabled,
            engine_pause,
            engine_resume,
            profiles_list,
            profiles_get,
            profiles_upsert,
            profiles_delete,
            profiles_set_active,
            bindings_upsert,
            bindings_delete,
            gesture_test_start,
            gesture_test_stop,
            actions_catalog,
            actions_test_execute,
            config_get,
            config_update,
            config_export,
            config_import,
            stats_get_summary,
            stats_reset
        ])
        .run(tauri::generate_context!())
        .expect("error while running Noctyl Touch");
}
