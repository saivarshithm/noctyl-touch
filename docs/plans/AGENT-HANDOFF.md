# Agent Handoff (Phase 1: Agents A + B complete)

This file is for handing work to other AI agents (Codex/others) without losing context.

## Project
- **Name:** Noctyl Touch
- **Tagline:** Your touchpad, reforged.
- **Goal:** Free, pro-grade Windows touchpad control app (no subscription), then Mac/Linux.
- **Colors (only 3):** Obsidian `#0D1117`, Volt Lime `#B8FF3C`, Cloud `#F2F5F7`

## Current state
- Phase 0 foundation complete and pushed to public GitHub `saivarshithm/noctyl-touch`
- **Agent B (Core engine) DONE** in `crates/core`:
  - `input.rs`: `TouchContact`/`TouchFrame`/`ContactPhase` normalized types
  - `engine.rs`: `GestureEngine` state machine (edge slide, top zones, corners, draw templates),
    `EngineMode` (`Disabled`/`Idle`/`Armed`), `EngineEvent`, incremental edge-slide deltas,
    multi-touch cancel, long-press tap guard, 7 unit tests
- **Agent A (Windows input) DONE** in `crates/platform-windows`:
  - `hid_report.rs`: PTP HID report parser (3 layouts, confidence/empty-lift handling), 4 unit tests
  - `raw_input.rs`: `probe_device()`, `start_runtime(options, event_tx) -> RuntimeHandle`,
    message-only Raw Input window + Right Ctrl hold-to-activate WH_KEYBOARD_LL hook,
    command queue (`set_enabled`, `set_profile`, `stop`), `events()` receiver
  - `actions.rs`: `execute_core_action` (volume steps via SendInput, media/window/shortcut combos,
    URL/app launch via ShellExecuteW)
  - Pipeline test in `crates/platform-windows/tests/pipeline.rs` (HID -> engine events)
- Verification: `cargo test --workspace` passes (12 tests).

## Remaining split work
1. **Agent C (Desktop integration):** wire Tauri commands/events to `noctyl_platform_windows::start_runtime`,
   stream `EngineEvent`s as Tauri events, persist profiles/config JSON, device status view,
   activation-key config, HUD overlay window. `apps/desktop/src-tauri` is still a placeholder.
2. **Agent D (Website/polish):** Astro interactive demo, screenshots, docs pages, release/download links.
   Website deps not installed locally yet (`npm install` in `apps/website`).

## Agent C API cheat sheet
```rust
use noctyl_platform_windows::{probe_device, start_runtime, RuntimeOptions};
use noctyl_core::{Profile, EngineEvent};

let status = probe_device();
let handle = start_runtime(RuntimeOptions { profile: Some(Profile::global_default()), config: None }, None)?;
for event in handle.events().try_iter() { /* forward to Tauri event bus */ }
handle.set_enabled(true);
handle.set_profile(new_profile);
handle.stop();
```
- Hold **Right Ctrl** to arm gestures; release returns to normal touchpad behavior.
- Right-edge slide -> `media.volume` (incremental per-frame deltas -> smooth volume steps).
- Left-edge slide -> `system.brightness` (reserved; DDC/driver bridge pending).
- `probe_device()` enumerates HID digitizer/touchpad devices via `GetRawInputDeviceList` + `HidP_GetCaps`.

## Phase 1 acceptance target
- [x] Hold activation key -> edge slide controls volume on Windows (engine + HID + SendInput wired)
- [ ] Dashboard shows live device/engine state (Agent C)
- [ ] Profile JSON save/load works (Agent C)
- [x] Automated tests for core/engine/HID/pipeline; no polling in input path

## Rules
- Keep core free (no paywall/subscription)
- No telemetry/touch data upload
- Keep UI to 3-color system
- Prefer Rust for performance-critical paths
- Local Windows GNU builds need `dlltool.exe` on PATH (MSVC host/CI needs no extra setup)
