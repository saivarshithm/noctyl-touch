# Agent Handoff (Phase 0 complete foundation)

This file is for handing work to other AI agents (Codex/others) without losing context.

## Project
- **Name:** Noctyl Touch
- **Tagline:** Your touchpad, reforged.
- **Goal:** Free, pro-grade Windows touchpad control app (no subscription), then Mac/Linux.
- **Colors (only 3):** Obsidian `#0D1117`, Volt Lime `#B8FF3C`, Cloud `#F2F5F7`

## Current state (Phase 0 done)
- Monorepo scaffolded (`apps/desktop`, `apps/website`, `crates/core`, `crates/platform-windows`)
- Docs written: master plan, API contract, UI face spec, build plan
- Rust core schema compiles (`cargo check -p noctyl_core`)
- Desktop UI face scaffolded (Tauri+React shell, masterpiece dashboard mock)
- Website scaffolded with **Astro** (fast static site) + same theme
- GitHub repo public (push after this phase)

## Split work (recommended)
1. **Agent A (Rust/Windows input):** implement Precision Touchpad Raw Input/HID reader in `crates/platform-windows`, emit normalized touch frames.
2. **Agent B (Core engine):** gesture state machine (edge slide, zones, corners, draw recognition), tests in `crates/core`.
3. **Agent C (Desktop integration):** wire Tauri commands/events, real settings persistence, HUD overlay window.
4. **Agent D (Website/polish):** Astro interactions, screenshots, docs pages, release/download links.

## Phase 1 acceptance target
- Hold activation key -> edge slide controls volume on Windows
- Dashboard shows live device/engine state
- Profile JSON save/load works
- No crashes, low idle CPU

## Rules
- Keep core free (no paywall/subscription)
- No telemetry/touch data upload
- Keep UI to 3-color system
- Prefer Rust for performance-critical paths
