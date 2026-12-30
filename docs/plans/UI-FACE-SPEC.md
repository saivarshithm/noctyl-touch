# Noctyl Touch — UI Face Spec (Phase 0)

## Brand
- Name: **Noctyl Touch**
- Tagline: **Your touchpad, reforged.**
- Voice: precise, calm, premium, technical (not flashy)

## 3-color system (strict)
- Obsidian `#0D1117` (80%) — background/shell
- Cloud `#F2F5F7` (15%) — text/surfaces
- Volt Lime `#B8FF3C` (5%) — active/accent/CTA/focus

Allowed variants: alpha/opacity of the same 3 colors only.

## Typography
- DM Sans: UI/body
- Space Grotesk: headings/metrics
- JetBrains Mono: key combos / technical labels

## Visual style
- Dark precision + soft glass layers
- Thin borders (`Cloud` 8–12% alpha)
- Lime glow only for active/focused states
- Smooth motion: 180–260ms, cubic-bezier(0.2, 0.8, 0.2, 1)

## Desktop screens (v1)
1. **Overview** (default)
   - Hero status + master toggle + profile/modifier
   - Live touchpad preview
   - Stats cards (gestures today, most used, CPU/RAM)
   - Preset cards
2. **Touchpad Map**
   - Interactive touchpad regions (edges/buttons/corners/draw)
   - Context panel for action assignment and sensitivity
3. **Gestures**
   - Draw-train-save flow (3 samples)
4. **Profiles**
   - Global + per-app overrides
5. **Actions**
   - Categorized Windows actions + custom shortcut builder
6. **Settings**
   - Touch sensitivity, overlay, privacy, startup, diagnostics

## HUD overlay
- Minimal floating pill/card
- Shows only active gesture/action feedback
- No persistent clutter

## Website sections (same theme)
- Hero + CTA (Download for Windows Free)
- Interactive touchpad demo
- Dashboard preview
- Features grid
- Privacy/performance
- Roadmap (Windows now, Mac/Linux next)
- FAQ/footer

## UX rules
- Free forever messaging visible but not loud
- No account/login flows
- Every control has safe default/reset
- Test mode before applying risky actions
- Fast load, no heavy animations on low-end devices
