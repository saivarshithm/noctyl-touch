<p align="center"><img src="apps/desktop/public/noctyl.svg" width="84" alt="Noctyl Touch"></p>

<h1 align="center">Noctyl Touch</h1>

<p align="center"><strong>Control your Windows laptop from the edges of your touchpad.</strong><br>
Hold Right Ctrl to use gestures. Release it to point and scroll as usual.</p>

<p align="center">
  <a href="https://github.com/saivarshithm/noctyl-touch/releases/latest/download/Noctyl-Touch-x64-setup.exe"><strong>Download for Windows</strong></a> ·
  <a href="https://saivarshithm.dev/noctyl-touch/">Website</a> ·
  <a href="https://saivarshithm.dev/noctyl-touch/docs/">Docs</a> ·
  <a href="https://github.com/saivarshithm/noctyl-touch/releases">Releases</a>
</p>

<p align="center">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%2F%2011-black?labelColor=333333">
  <img alt="Latest version" src="https://img.shields.io/github/v/release/saivarshithm/noctyl-touch?labelColor=333333&amp;color=black">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-black?labelColor=333333"></a>
</p>

![Noctyl Touch overview showing the activation key and default edge bindings](assets/dashboard.png)

## First run

Install the x64 build on Windows 10 or 11 with a Precision Touchpad. The installer is unsigned. Compare the output of the following command with [SHA256SUMS.txt](https://github.com/saivarshithm/noctyl-touch/releases/latest/download/SHA256SUMS.txt) from the same release.

```powershell
Get-FileHash .\Noctyl-Touch-x64-setup.exe -Algorithm SHA256
```

Open **Gestures → Start test session** to try a mapping without sending a Windows action. Hold **Right Ctrl**, slide one finger along either side, then lift your finger and release the key. Stop the session to use the controls.

| Gesture | Default behavior |
| --- | --- |
| Right edge, up or down | Raise or lower volume using the Windows volume display |
| Left edge, up or down | Adjust laptop brightness through WMI, with DDC/CI fallback on compatible displays |
| Tap a corner or top zone | Assign a shortcut in **Touchpad Map** |
| Draw a V, Z, or circle | Add a binding in **Gestures**, then choose its action in **Touchpad Map** |

## Make it yours

- **Gestures** saves a single stroke under a name you choose. Draw it again with the same name to retrain it.
- **Profiles** matches foreground executable names such as `notepad.exe`. The first enabled match wins. Missing triggers inherit global bindings.
- **Settings** changes the activation key, overlay placement, and duration. Use **Pause 10 min** for a temporary break.

Settings, trained strokes, and counters stay in `%APPDATA%\Noctyl Touch`. The app requires no account or subscription. Export a backup from **Profiles** before switching computers.

## Development

Use Rust stable with MSVC, WebView2, the Visual Studio C++ build tools, and Node.js 22.

```powershell
npm --prefix apps/desktop ci
npm --prefix apps/desktop run build
cargo test --workspace --locked
npm --prefix apps/desktop run tauri dev
```

The [gesture engine](crates/core) processes normalized contacts. The [Windows adapter](crates/platform-windows) handles device reports and system actions. The [desktop app](apps/desktop) combines Tauri and React.

<details>
<summary>Website and release workflow</summary>

```powershell
npm --prefix apps/website ci
npm --prefix apps/website run build
python apps/website/tests/test_built_site.py -v
```

Changes under `apps/website` on main deploy to GitHub Pages after the site checks pass. For Windows releases, align the desktop package, Tauri configuration, and Cargo workspace versions, refresh both lockfiles, and push a matching `vX.Y.Z` tag. The [release workflow](.github/workflows/release.yml) builds the NSIS installer, runs workspace tests, and checks the download hash before publication.

</details>

[MIT license](LICENSE)
