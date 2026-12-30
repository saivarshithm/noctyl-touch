# Noctyl Touch

**Noctyl Touch** is a free, no-subscription, pro-grade **Windows touchpad control utility** (Mac/Linux planned).  
It turns a precision touchpad into a fast control surface (edge sliders, tap zones, corners, draw gestures) while an activation key is held — then returns to normal touchpad behavior on release.

> Status: **Windows MVP and Phase 2 implemented in source** — Rust gesture core, Windows Precision Touchpad Raw Input/HID adapter, Tauri dashboard + HUD overlay, local profile/config persistence, and Astro website (interactive demo, docs, download page). The Windows x64 installer is unsigned.
> This repo is public for transparency and collaboration. The product is being built in the open.

## Why this repo exists
This project is being developed as a real product (not a demo-only UI):
- **Windows-first** implementation
- **Free forever** core features (no account, no subscription)
- **Fast and lightweight** runtime (Rust core, event-driven design)
- **Cross-platform-ready** architecture (Windows now, macOS/Linux next)

## Product goals (v1)
- Hold-to-activate touchpad control layer (safe, no permanent takeover)
- Edge sliders: volume / brightness / scroll / zoom / desktop switching (configurable)
- Top tap zones (1–8 actions)
- Corner actions
- 1-stroke draw gestures (trainable)
- Per-app profiles (global + overrides)
- Built-in Windows shortcut/action library
- Beautiful dark dashboard + minimal on-screen HUD
- Local-only config and stats (no telemetry required)

## 3-color design system (locked)
- **Obsidian** `#0D1117` (base/background)
- **Volt Lime** `#B8FF3C` (accent/active/CTA)
- **Cloud** `#F2F5F7` (text/surfaces)

Typography direction:
- UI: DM Sans
- Headings: Space Grotesk
- Shortcuts/keys: JetBrains Mono

## Repo layout (monorepo)
```text
.
├─ apps/
│  ├─ desktop/              # Tauri + React desktop app (Windows-first UI shell)
│  └─ website/              # Astro static marketing site (same design system, fast/minimal JS)
├─ crates/
│  ├─ core/                 # Platform-agnostic engine: gestures, profiles, actions schema
│  └─ platform-windows/     # Windows integration (Raw Input/HID hooks, SendInput, app detection)
├─ docs/
│  ├─ plans/                # Product/architecture/API plans
│  └─ build/                # Build/release notes and checklists
├─ assets/                  # Branding/screenshots/static assets
├─ .github/workflows/       # CI (Rust workspace + desktop UI + Astro website)
├─ Cargo.toml               # Rust workspace
└─ README.md
```

## Architecture (high level)
Noctyl Touch is split into **fast native core** + **polished UI shell**:

1. **Input Layer (platform-specific)**
   - Windows: Precision Touchpad / Raw Input (HID) contact stream
   - Emits normalized contact frames (x/y/id/tip/down/up/scan time)

2. **Gesture Engine (Rust, platform-agnostic)**
   - Stateful detectors: edge slide, tap zones, corners, hold+move, 1-stroke shape
   - Debounce, dead zones, palm rejection, confidence scoring
   - Per-profile mapping resolution (app override -> global fallback)

3. **Action Engine (platform-specific execution)**
   - Executes actions (media keys, key combos, shell/URL/app launch, virtual desktop actions)
   - Safety gates (activation key required, cooldowns, test mode)

4. **UI + Overlay (Tauri/React)**
   - Dashboard for mapping/settings/profiles
   - Lightweight HUD overlay for active gesture feedback

5. **Local Store**
   - JSON config/profiles/stats in user app data (no cloud required)

## API (internal + optional local API plan)
The app is designed around a local command/API boundary so UI, automation, and future integrations can share the same contract.

### Internal app API (Tauri commands / Rust service)
Implemented in `apps/desktop/src-tauri/src/lib.rs` (see `docs/plans/API-CONTRACT.md`):
- `device_get_status`, `device_get_capabilities`
- `engine_get_state`, `engine_set_enabled`, `engine_pause`, `engine_resume`
- `profiles_list`, `profiles_get`, `profiles_upsert`, `profiles_delete`, `profiles_set_active`
- `bindings_upsert`, `bindings_delete`, `gesture_test_start`, `gesture_test_stop`
- `actions_catalog`, `actions_test_execute`
- `config_get`, `config_update`, `config_export`, `config_import`
- `stats_get_summary`, `stats_reset`

Events: `noctyl://engine-state`, `noctyl://gesture-event`, `noctyl://action-fired`, `noctyl://hud-update`, `noctyl://device-changed`.

### Optional local developer API (Phase 2+, disabled by default)
For power users/automation (localhost only, token-protected):
- `GET /v1/health`
- `GET /v1/device`
- `GET /v1/profiles`
- `POST /v1/actions/test`
- `POST /v1/engine/pause`

Security defaults:
- bind to `127.0.0.1` only
- disabled by default
- random local token
- no remote access, no telemetry

See: `docs/plans/NOCTYL-TOUCH-MASTER-PLAN.md` and `docs/plans/API-CONTRACT.md`

## Performance & robustness principles
- Event-driven input pipeline (no busy polling loops)
- Low-latency gesture recognition (<30ms target for local actions)
- Zero/near-zero idle CPU when inactive
- No blocking work on input thread
- Safe fallbacks when device capabilities differ
- Local-first config and explicit recovery/reset path

## Development (Phase 1 / current)
### Prerequisites
- Windows 10/11 (Precision Touchpad recommended for full features)
- Node.js + npm
- Rust stable toolchain (`rustc`, `cargo`)
- Tauri v2 prerequisites for Windows (MSVC build tools + WebView2)

### Quick checks
```bash
cargo --version
node --version
npm --version
```

### Workspace commands
```bash
# Rust workspace: core + Windows adapter + Tauri backend
cargo check --workspace
cargo test --workspace

# Desktop app (dashboard + HUD overlay window)
cd apps/desktop
npm install
npm run build
npm run tauri dev

# Website (Astro: interactive demo, docs, download)
cd apps/website
npm install
npm run build
npm run dev
```

> Hold **Right Ctrl** (configurable: Right Shift / Right Alt / Left Ctrl / Left Shift / Left Alt) to arm gestures; release to restore normal touchpad behavior.
> Config is stored locally at `%APPDATA%\Noctyl Touch\config.json`.
> Local GNU Rust toolchains require `dlltool.exe`/`windres.exe` on PATH for `windows` and Tauri builds; CI uses MSVC (`windows-latest`) with no extra setup.

## Build / Release plan (separate from dev plan)
- **Dev plan**: feature phases (engine, UI, integration, polish)
- **Build plan**: packaging/signing/release channels/checksums
- **Website deploy plan**: static deploy (GitHub Pages/Cloudflare Pages) independent from app binaries

Build tracks are documented in `docs/build/` so product planning and release operations stay separate.

## Roadmap
- [x] Phase 0: Foundation (repo, naming, design system, architecture/API plan)
- [x] Phase 1: Windows MVP (core engine, PTP HID Raw Input, Tauri dashboard, config persistence, HUD overlay, website polish)
- [x] Phase 2: Gesture draw trainer + per-app profiles + HUD polish
- [x] Phase 3: Installer/release pipeline + website publish
- [ ] Phase 4: macOS backend
- [ ] Phase 5: Linux backend

### Using the Windows MVP and Phase 2 features

- In **Draw gestures**, name a stroke, draw it on the training surface, select an action, and save it. The template belongs to the selected profile and travels with its JSON export. Start a test session to see recognition feedback while OS gesture actions are suspended.
- In **Profiles**, use **Match apps** to associate a custom profile with foreground executable names (for example, `notepad.exe`). Matching is case-insensitive. The first enabled match wins, and missing triggers inherit global bindings. On an unmatched application, a manually selected general-purpose profile stays active; an application-specific selection falls back to the global profile.
- In **Touchpad Map**, choose a zone count from one to eight and the zone to bind. Corner taps take priority inside the corner region.
- In **Settings**, choose the HUD position and display duration. The HUD shows the gesture position for edge slides. Brightness adjustment requires a monitor exposing the Windows physical-monitor brightness API. Usage counts track successfully dispatched actions and persist beside the config in `stats.json`.
## Releases and deployment

[Website](https://saivarshithm.dev/noctyl-touch/) · [Windows installer and checksum](https://github.com/saivarshithm/noctyl-touch/releases/latest)

To verify the unsigned installer, run `Get-FileHash .\Noctyl-Touch-x64-setup.exe -Algorithm SHA256` and compare the result with `SHA256SUMS.txt` from the same release.

For a new release, align the desktop package, Tauri config and Cargo workspace versions, refresh lockfiles and push a matching `vX.Y.Z` tag. GitHub Actions builds the NSIS package on Windows, runs the workspace tests and verifies the checksum before publishing both assets. To package locally on Windows, run `npm ci` and `npm run tauri build -- --bundles nsis -- --locked` in `apps/desktop`.

Changes under `apps/website` on main deploy to GitHub Pages after the built site tests pass. The site uses the `/noctyl-touch/` base path.

## Contributing (developer-focused)
Contributions are welcome once the core interfaces stabilize.

### Good first contribution areas (upcoming)
- Gesture mapping UI components
- Action catalog definitions
- Docs/tests for core gesture math
- Website demo interactions

### Contribution workflow (planned)
1. Open an issue describing the change
2. Keep PRs small and phase-scoped
3. Include tests/docs for core logic changes
4. Follow the design tokens and API contracts

## Security / Privacy
- No account required
- No subscription/paywall for core features
- No touch input upload
- Local config only by default
- Any local API must be opt-in, localhost-only, token-protected

## License
MIT (see `LICENSE`).

## Name
**Noctyl Touch** is the product name for this touchpad-control project.  
Tagline: *Your touchpad, reforged.*
