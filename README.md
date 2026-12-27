<div align="center">
  <img src="assets/icons/128x128.png" width="84" height="84" alt="Hydra Logo" />
  <h1>Hydra</h1>
  <p><strong>Fast, Pure-Rust Windows 11 Command Launcher (Raycast / Spotlight style)</strong></p>
  <p>Zero WebView2 &middot; Zero Electron &middot; Single Standalone <code>hydra.exe</code> &middot; GPU-Accelerated with Iced 0.14</p>
  <p>
    <a href="https://github.com/IsoumaNaN/Hydra/actions/workflows/ci.yml">
      <img src="https://github.com/IsoumaNaN/Hydra/actions/workflows/ci.yml/badge.svg" alt="CI" />
    </a>
    <a href="https://github.com/IsoumaNaN/Hydra/actions/workflows/release.yml">
      <img src="https://github.com/IsoumaNaN/Hydra/actions/workflows/release.yml/badge.svg" alt="Release" />
    </a>
    <a href="https://github.com/IsoumaNaN/Hydra/releases">
      <img src="https://img.shields.io/github/v/release/IsoumaNaN/Hydra?include_prereleases&label=release" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/platform-Windows%2011-0078D4" alt="Windows 11" />
    <img src="https://img.shields.io/badge/rust-Pure%20Rust%20%2B%20Iced%200.14-orange" alt="Pure Rust + Iced 0.14" />
  </p>
</div>

---

## Why Hydra?

**Hydra** is a keyboard-first command palette and desktop launcher engineered specifically for **Windows 11** in **100% pure Rust**:

- **Zero WebView2 / Zero Node.js:** Built directly on `iced 0.14` (`wgpu`) and Win32/COM APIs — ships as a single portable `hydra.exe` with no `msedgewebview2.exe` subprocesses.
- **Native Windows 11 Materials:** Uses the official Win11 22H2+ DWM System Backdrop API (`DWMSBT_TRANSIENTWINDOW` Acrylic, `DWMSBT_MAINWINDOW` Mica, `DWMWCP_ROUND` 8px rounded corners) and positions automatically on the active cursor monitor (DPI-aware).
- **Instant & Quiet:** Fuzzy search powered by `nucleo-matcher` with 1-to-1 **Vietnamese diacritic folding** and SQLite frecency ranking; event-driven clipboard, tray, and hotkey threads consume ~0% CPU at idle.

---

## Features

| Module | Capabilities |
| :--- | :--- |
| **App Launcher** | Enumerates Win32 Start Menu apps, UWP / Microsoft Store apps, and PWAs via `FOLDERID_AppsFolder` (`IShellItem2` + `PKEY_AppUserModel_ID`) and `.lnk` targets; disk-cached PNG icons; `Run as Administrator`, `Open File Location`, pinning, and frecency ranking. |
| **Rust File Indexer** | Self-contained multi-threaded file indexer (`ignore` + `notify` real-time watcher) with startup snapshot cache, wildcard ignore patterns (`node_modules`, `.git`, `*.tmp`, ...), and a split-pane **File Search** view with live text/code, image, and folder previews. |
| **Calculator & Color Converter** | Instant math, unit conversions (`100 km to miles`, `16 GB to MB`), percentages, and base conversions (`0xff to dec`) powered by `fend-core` (with 50ms timeout guard), plus live `#HEX` / `rgb()` / `hsl()` color preview and conversion. |
| **Clipboard History & Auto-Paste** | Zero-polling Win32 `AddClipboardFormatListener` capturing text, colors, and images (`CF_DIB`/`CF_DIBV5` &rarr; PNG) with SHA-256 deduplication, Windows privacy format & password-manager exclusions, pinning, and `Enter` **auto-paste** directly into your previous active window. |
| **Window Switcher & DWM Snapping** | Lists visible desktop windows (filtering cloaked UWP shells) to focus or close, plus 8 pixel-accurate Win11 snap layouts (*Left/Right/Top/Bottom Half*, *Maximize*, *Center 75%*, *Almost Max 90%*, *Next Display*) compensating `DWMWA_EXTENDED_FRAME_BOUNDS` invisible borders. |
| **System Commands** | Native Win32 controls: Lock, Sleep, Restart & Shut Down (with confirmation dialog), Empty Recycle Bin, Core Audio Mute / Volume &plusmn;10%, Toggle Windows Dark/Light Mode, Task Manager, and `ms-settings:` deep links. |
| **Process Manager, Port Killer & Dev Utils** | Inspect/kill processes or process trees (`sysinfo`), find & kill listening TCP ports via `GetExtendedTcpTable` (`port 3000`), and run inline tools (`uuid`, `now`/`ts`, `b64`/`b64d`, `url`/`urld`, `sha256`, `md5`, `ip`, `lorem`). |
| **Web Bangs & Quicklinks** | Built-in search bangs (`g`, `gh`, `yt`, `mdn`, `rs`, `npm`, `wiki`), direct URL/`localhost` detector, Google fallback, and customizable SQLite Quicklinks. |

---

## Themes & Custom Theme Studio

Hydra ships with **9 calm, high-contrast themes** (zero neon clutter) harmonized with Windows 11 Acrylic/Mica tints, including 3 bundled artworks and a **Custom Theme Studio** supporting your own local wallpapers/GIFs, custom accent colors, opacity, framing (`Right / Center / Top / Left`), and subtle ambient particle overlays.

<table>
  <tr>
    <th width="33%">Anime Dusk (<code>theme waifu</code>)</th>
    <th width="33%">Nordic Winter (<code>theme giang sinh</code>)</th>
    <th width="33%">Lacquer Tết (<code>theme tet</code>)</th>
  </tr>
  <tr>
    <td><img src="assets/themes/anime-waifu.jpg" alt="Anime Dusk theme artwork" width="100%" /></td>
    <td><img src="assets/themes/christmas.jpg" alt="Nordic Winter Christmas theme artwork" width="100%" /></td>
    <td><img src="assets/themes/tet.jpg" alt="Lacquer Tet theme artwork" width="100%" /></td>
  </tr>
</table>

Additional built-in presets: **Obsidian** (System/Dark/Light), **Rosé Dusk**, **Tokyo Midnight**, **Nordic Mist**, **Everforest**, and **Custom Studio**. Switch themes live from Root Search without closing Hydra (`theme waifu`, `theme giang sinh`, `theme tet`, `theme tokyo`, `theme effects`, etc.) or press `Ctrl + ,` &rarr; **Themes**.

---

## Keyboard Shortcuts & Prefixes

| Shortcut / Prefix | Action |
| :--- | :--- |
| `Alt + Space` | Toggle Hydra on the active cursor monitor *(configurable)* |
| `Alt + Shift + V` | Open **Clipboard History** directly *(configurable)* |
| `Ctrl + K` | Open contextual **Actions Panel** for the selected item |
| `Ctrl + ,` | Open **Settings & Custom Theme Studio** |
| `Enter` / `Ctrl + Enter` | Run primary / secondary action (e.g. Open / Open File Location) |
| `Ctrl + P` | Pin or unpin selected item |
| `Esc` | Close overlay &rarr; clear query &rarr; return to Root &rarr; hide Hydra |
| `f <query>` | Search indexed files and folders |
| `cb <query>` | Search clipboard history |
| `w <query>` | Switch or snap open windows |
| `kill <query>` / `port <num>` | Search processes or kill a listening TCP port |
| `g` / `gh` / `yt` / `rs` / `npm` `<q>` | Search Google, GitHub, YouTube, crates.io, or npm |

---

## Installation

1. Download the latest **`hydra-windows-x64.exe`** (or portable `.zip`) from [**GitHub Releases**](https://github.com/IsoumaNaN/Hydra/releases).
2. Run `hydra.exe` — no installer, no admin rights, and no WebView2 runtime required.
3. Press **`Alt + Space`** to launch Hydra (enable *Launch at Windows Startup* anytime in `Ctrl + ,` &rarr; **General**).

> **Note:** Hydra stores its local database, cached icons, and clipboard images under `%LOCALAPPDATA%\Hydra`.

---

## Building from Source

### Prerequisites
- **Windows 11** (x64)
- **Rust stable** (`x86_64-pc-windows-msvc`)
- **Visual Studio C++ Build Tools** & **Windows 10/11 SDK**

### Commands

```powershell
git clone https://github.com/IsoumaNaN/Hydra.git
cd Hydra

# Run all workspace tests & strict lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Run in development mode
cargo run --bin hydra

# Build optimized standalone release binary (LTO + stripped)
cargo build --release --bin hydra
# Output: target\release\hydra.exe
```

---

## Architecture

```text
Hydra/
├── Cargo.toml                  # Rust workspace root (LTO + strip release profile)
├── assets/
│   ├── icons/                  # App & tray icons embedded via build.rs / include_bytes!
│   └── themes/                 # Bundled theme artworks (anime-waifu, christmas, tet)
├── crates/
│   ├── hydra-core/             # Pure Rust core: SearchEngine, SQLite WAL, Win32 helpers, 8 providers
│   └── hydra-app/              # Iced 0.14 GPU UI: Win11 DWM backdrop, tray, hotkeys, themes, 6 views
└── .github/workflows/
    ├── ci.yml                  # Automated test & clippy checks on Windows
    └── release.yml             # Tagged & manual Windows x64 release builds + SHA-256 checksums
```

---

## Creating a Release

Push a version tag matching `v*` (or trigger **Release** manually from the **Actions** tab):

```powershell
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions automatically runs all workspace tests and Clippy checks, builds the optimized `x86_64-pc-windows-msvc` release binary, generates `SHA256SUMS.txt`, and publishes `hydra-windows-x64.exe` and `hydra-<tag>-windows-x64.zip` to GitHub Releases.
