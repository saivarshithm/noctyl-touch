# Noctyl Touch — Master Plan (Phase 0+)

## 0. Product decision (locked for now)
- **Product name:** Noctyl Touch
- **Tagline:** Your touchpad, reforged.
- **Platform priority:** Windows first, then macOS, then Linux
- **Pricing:** Free forever (core), no subscription, no account
- **Brand colors (exactly 3):** Obsidian `#0D1117`, Volt Lime `#B8FF3C`, Cloud `#F2F5F7`

## 1. What we are building
A pro-grade touchpad utility that temporarily turns a touchpad into a configurable control surface while an activation key is held.

### Core user value
- Faster actions without leaving the touchpad
- Customizable per-app workflows
- Premium, smooth, lightweight desktop experience
- Free and local-first

## 2. Scope split (important)

### A. Product/feature plan (what the app does)
- Gesture engine
- Action system
- Profiles
- Dashboard + HUD
- Settings/import-export

### B. Build/release plan (how we ship)
- CI, packaging, signing, release channels
- checksums, versioning, changelog
- website deploy pipeline

### C. Website/content plan (how we present)
- landing page + interactive demo
- docs/downloads
- public roadmap/changelog

These are separate tracks and must not block each other.

## 3. Windows-first MVP (v1) feature plan

### MVP must-have
1. Activation hold mode (modifier key)
2. Edge sliders (left/right/top/bottom configurable)
3. Top tap zones (1-8)
4. Corner actions
5. Draw gesture (1-stroke) with 3x training
6. Per-app profiles (override global)
7. Windows actions library (media/system/window/browser/edit/custom)
8. Dashboard UI (Overview, Touchpad Map, Gestures, Profiles, Actions, Settings)
9. HUD overlay (minimal)
10. JSON import/export
11. Local-only stats/settings

### V1.1+
- Gesture recorder improvements
- Macro sequences/timelines
- Plugin/action packs
- Optional localhost API + CLI
- Cloud sync (only if ever requested; default off)

## 4. Architecture (speed + robustness)

## 4.1 Design principles
- Event-driven, no polling loops on input path
- Rust core for deterministic low-latency processing
- UI isolated from input thread
- Platform adapters behind traits
- Safe defaults and fallback mode
- Local-first persistence

## 4.2 Runtime layers
1. **Platform Input Adapter** (Windows first)
   - Reads Precision Touchpad contacts (Raw Input/HID path)
   - Normalizes to `TouchFrame`
2. **Gesture Engine Core** (pure Rust)
   - Maintains state machine
   - Emits `GestureEvent` with confidence
3. **Mapping Resolver**
   - Resolves app profile override -> global profile
4. **Action Executor**
   - Executes mapped action via platform action backend
5. **UI Bridge / API**
   - Tauri commands for desktop UI
   - (future) localhost API for automation
6. **Store**
   - JSON config, profiles, gestures, local stats

## 4.3 Latency budget (target)
- Input read -> normalized frame: < 2 ms
- Frame -> gesture decision: < 5 ms
- Decision -> action dispatch: < 10 ms
- End-to-end local action: < 30 ms typical

## 4.4 Robustness controls
- Activation key gate (prevents accidental triggers)
- Dead zones / jitter filtering / palm rejection
- Cooldowns per action type
- Confidence thresholds for draw gestures
- Device capability detection and graceful fallback
- Panic-safe logging and config recovery

## 5. API plan (if/when needed)

## 5.1 Internal API now (Phase 1)
Use Tauri command API as the primary interface.

### Command groups
- Device: `device_get_status`, `device_list_capabilities`
- Engine: `engine_start`, `engine_stop`, `engine_pause`, `engine_resume`
- Profiles: `profiles_list`, `profiles_upsert`, `profiles_delete`, `profiles_set_active`
- Gestures: `gestures_list`, `gestures_upsert`, `gestures_delete`, `gestures_test`
- Actions: `actions_catalog`, `actions_test_execute`
- Config: `config_get`, `config_update`, `config_export`, `config_import`
- Stats: `stats_summary`

## 5.2 Optional local developer API (Phase 2+)
A localhost HTTP/WS API is useful for:
- power-user automation
- debugging tools
- integration with other Noctyl apps

### Default security posture
- Disabled by default
- Bind `127.0.0.1` only
- Random bearer token stored locally
- Per-endpoint permission scopes
- No CORS for arbitrary web origins

### Proposed endpoints
- `GET /v1/health`
- `GET /v1/device/status`
- `GET /v1/profiles`
- `POST /v1/profiles/:id/activate`
- `POST /v1/actions/test`
- `POST /v1/engine/pause`
- `POST /v1/engine/resume`
- `GET /v1/stats/summary`

## 6. Data model (initial)

### Profile
- id, name, isGlobal, appMatchers[], enabled
- bindings: edges, topZones, corners, gestures

### GestureBinding
- trigger type + region + constraints
- action ref
- sensitivity/confidence overrides

### Action
- type (`key_combo`, `media`, `system`, `app_launch`, `url`, `command`, `text`)
- payload
- safe metadata (label, icon, category)

### DrawGesture
- id, name, points template(s), threshold, action ref

## 7. UI plan (face work)

### Desktop (masterpiece dashboard)
- Dark precision visual language (Obsidian/Volt Lime/Cloud)
- Overview dashboard with live touchpad preview
- Touchpad Map editor (signature screen)
- Gesture trainer
- Profiles and Actions catalog
- Settings + Diagnostics
- Minimal HUD overlay

### Website
- Same visual identity
- Hero + interactive touchpad demo + dashboard preview + FAQ
- Fast static site, no trackers
- Public repo/download/docs links

## 8. Phase 0 execution (this session target)
- [x] Name locked: Noctyl Touch
- [x] Repo initialized
- [x] Monorepo structure scaffolded
- [x] README (developer-focused) added
- [x] Master plan + API contract docs added
- [x] Rust core schema scaffold started
- [x] Desktop + website UI scaffolds started
- [ ] First public GitHub push (after commit)

## 9. Phase 1 next (after Phase 0 push)
- Implement Windows touchpad capability probe
- Implement hold-to-activate state machine
- Implement right-edge volume slider end-to-end
- Wire Tauri commands to core engine
- Add basic tests for gesture math and mapping resolution

## 10. Success criteria for Phase 0
- Another agent can clone repo and understand product + architecture quickly
- Work can be split by folders without confusion
- Naming, colors, and API direction are explicit
- Public repo is safe (no secrets) and professional
