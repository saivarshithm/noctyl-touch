# Agent Handoff

This file is for handing work to other AI agents (Codex/others) without losing context.

## Project
- **Name:** Noctyl Touch
- **Tagline:** Your touchpad, reforged.
- **Goal:** Free, pro-grade Windows touchpad control app (no subscription), then Mac/Linux.
- **Colors (only 3):** Obsidian `#0D1117`, Volt Lime `#B8FF3C`, Cloud `#F2F5F7`

## Windows MVP and Phase 2 update

The current source includes descriptor-based Windows input, configurable tap zones, custom stroke training, foreground executable matching with global fallback, preview-only gesture sessions, persistent action counters, DDC/CI brightness on supported monitors, and configurable HUD placement and duration. See the README for the dashboard workflow. The Windows CI runs workspace tests; the website job also checks built links, fragments, and assets. Physical touchpad and monitor acceptance remains a separate manual check.

## Original Phase 1 handoff
- Public GitHub repo: `saivarshithm/noctyl-touch` (main branch, topics set).
- **Agent B (Core engine)** `crates/core`: `input.rs` normalized contact types; `engine.rs` `GestureEngine` state machine (edge slide incremental deltas, top zones, corners, 1-stroke draw templates, multi-touch/long-press guards), `EngineMode`, `EngineEvent`, 7 unit tests.
- **Agent A (Windows input)** `crates/platform-windows`: `hid_report.rs` PTP HID parser (3 layouts, 4 tests), `raw_input.rs` message-only Raw Input window + configurable activation-key `WH_KEYBOARD_LL` hook + `RuntimeHandle` commands, `actions.rs` `SendInput`/`ShellExecuteW` executor, `tests/pipeline.rs` HID→engine test.
- **Agent C (Desktop integration)** `apps/desktop`:
  - `src-tauri/src/lib.rs` implements the full internal Tauri command API from `API-CONTRACT.md` (23 commands), config load/persist to `%APPDATA%\Noctyl Touch\config.json`, live engine-state/gesture/action events, local stats, HUD overlay window show/hide positioning.
  - `src-tauri/tauri.conf.json` defines `main` + floating `hud` window (transparent, always-on-top, undecorated).
  - `src/api.ts` typed Tauri command/event bridge; `src/App.tsx` live dashboard (overview, touchpad map, binding editor, gesture test, profiles, actions catalog, settings); `src/Hud.tsx` minimal FED overlay.
  - Icons generated in `src-tauri/icons/`; `npm run build` passes; `cargo check --workspace` passes.
- **Agent D (Website/polish)** `apps/website`:
  - `src/pages/index.astro` with interactive browser touchpad demo (`src/scripts/touchpad-demo.ts`: arm with Right Ctrl/Shift/Alt or hold button, edge slides drive live HUD, top zone taps, draw stroke classifier).
  - `src/pages/docs.astro` (architecture, quick start, internal API table, 3-color system, privacy/license).
  - `src/pages/download.astro` (Windows in development, Mac/Linux planned, GitHub Releases link).
  - `src/layouts/Base.astro` OG tags; `npm run build` passes (3 static routes).

## Verification
- `cargo check --workspace` ✅ (12 Rust unit/integration tests from Agents A/B on MSVC CI)
- `cargo test -p noctyl_core -p noctyl_platform_windows` ✅ 12 tests
- `cd apps/desktop && npm run build` ✅
- `cd apps/website && npm run build` ✅

## Runtime cheat sheet
```rust
use noctyl_platform_windows::{probe_device, start_runtime, RuntimeOptions};
use noctyl_core::{Profile, EngineEvent};

let status = probe_device();
let handle = start_runtime(RuntimeOptions { profile: Some(Profile::global_default()), config: None }, None)?;
for event in handle.events().try_iter() { /* forward to Tauri event bus */ }
handle.set_enabled(true);
handle.set_activation_key("RightShift");
handle.set_profile(new_profile);
handle.stop();
```
- Default hold-to-activate key: **Right Ctrl**; configurable via Settings (`RightCtrl`, `RightShift`, `RightAlt`, `LeftCtrl`, `LeftShift`, `LeftAlt`).
- Right-edge slide → `media.volume` (incremental per-frame deltas); left-edge slide → `system.brightness` (reserved; DDC/driver bridge pending).
- Config lives at `%APPDATA%\Noctyl Touch\config.json`; export/import JSON supported.

## Original follow-up list (historical)
- Packaging/signing/installer + GitHub Releases (build track in `docs/build/`).
- Brightness DDC/CI or Windows display driver bridge.
- Per-app foreground window matcher, gesture drawing trainer UI, localhost developer API (off by default, `127.0.0.1`, token-protected).
- macOS/Linux platform adapters using the same `noctyl_core`.

## Rules
- Keep core free (no paywall/subscription)
- No telemetry/touch data upload
- Keep UI to 3-color system
- Prefer Rust for performance-critical paths
- Local Windows GNU builds need `dlltool.exe` + `windres.exe` on PATH (`RUSTFLAGS="-C link-self-contained=yes"` for Tauri check); MSVC/CI needs no extra setup
