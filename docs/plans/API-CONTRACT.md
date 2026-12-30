# Noctyl Touch API Contract (Draft)

This document defines the **internal app API** (Tauri commands) for v1 and the **optional localhost API** for later automation.

## 1) Internal API (Tauri commands) — primary for v1

## Conventions
- JSON request/response payloads
- `snake_case` for JSON fields
- Errors use structured objects:

```json
{
  "error": {
    "code": "validation_error",
    "message": "Profile name is required",
    "details": {"field": "name"}
  }
}
```

## Core types (summary)
- `DeviceStatus`: device detected, precision touchpad support, capabilities
- `Profile`: profile metadata + bindings
- `Binding`: trigger + action + constraints
- `Action`: typed action payload
- `GestureEvent`: runtime event emitted to UI/HUD
- `StatsSummary`: local-only counters

## Commands

### Device
- `device_get_status() -> DeviceStatus`
- `device_get_capabilities() -> DeviceCapabilities`

### Engine
- `engine_get_state() -> EngineState`
- `engine_set_enabled(enabled: bool) -> EngineState`
- `engine_pause(duration_ms?: number) -> EngineState`
- `engine_resume() -> EngineState`

### Profiles
- `profiles_list() -> ProfileSummary[]`
- `profiles_get(profile_id: string) -> Profile`
- `profiles_upsert(profile: Profile) -> Profile`
- `profiles_delete(profile_id: string) -> { deleted: bool }`
- `profiles_set_active(profile_id: string) -> { active_profile_id: string }`

### Gestures / bindings
- `bindings_upsert(profile_id: string, binding: Binding) -> Binding`
- `bindings_delete(profile_id: string, binding_id: string) -> { deleted: bool }`
- `gesture_test_start(profile_id: string) -> { session_id: string }`
- `gesture_test_stop(session_id: string) -> { stopped: bool }`

### Actions
- `actions_catalog() -> ActionDefinition[]`
- `actions_test_execute(action: Action) -> { ok: bool }`

### Config / persistence
- `config_get() -> AppConfig`
- `config_update(patch: Partial<AppConfig>) -> AppConfig`
- `config_export(path?: string) -> { path: string }`
- `config_import(path: string, mode: "merge" | "replace") -> { ok: bool }`

### Stats (local-only)
- `stats_get_summary() -> StatsSummary`
- `stats_reset() -> { ok: bool }`

## Events (Tauri event stream)
- `noctyl://engine-state` -> `EngineState`
- `noctyl://gesture-event` -> `GestureEvent` (for HUD/debug UI)
- `noctyl://action-fired` -> `ActionFiredEvent`
- `noctyl://device-changed` -> `DeviceStatus`

---

## 2) Optional Local Developer API (Phase 2+, disabled by default)

## Purpose
- automation/debugging
- integration with scripts or other local tools
- future Noctyl ecosystem apps

## Security (mandatory defaults)
- disabled by default
- bind `127.0.0.1` only
- bearer token required
- no public network exposure
- rate-limited action test endpoints
- explicit user opt-in in Settings

## HTTP endpoints (proposed)
- `GET /v1/health`
- `GET /v1/device/status`
- `GET /v1/engine/state`
- `POST /v1/engine/enable`
- `POST /v1/engine/disable`
- `POST /v1/engine/pause`
- `POST /v1/engine/resume`
- `GET /v1/profiles`
- `GET /v1/profiles/:id`
- `POST /v1/profiles/:id/activate`
- `GET /v1/actions/catalog`
- `POST /v1/actions/test`
- `GET /v1/stats/summary`

## WebSocket (optional)
- `WS /v1/events` for gesture/action/engine events (local token auth)

## Non-goals for local API
- no remote cloud control
- no telemetry upload
- no always-on public server
