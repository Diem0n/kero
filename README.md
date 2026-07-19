# 🐸 Kero

A tiny Pomodoro timer that lives in your system tray / menu bar. Built with [Tauri
2](https://tauri.app) — Rust backend, vanilla TypeScript frontend, no floating window, no dock
icon. The tray icon tints per phase (grey idle, green focus, teal break) and shows the `MM:SS`
countdown right next to it.

## Features

- Focus / short break / long break cycle, with a configurable long break every N sessions
- Runs entirely in Rust, so the timer never drifts and keeps ticking regardless of window state
- Tray menu: Start/Pause, Skip, Reset, Settings, Quit
- Optional system notification + sound on each phase change
- Optional launch-on-login
- Settings persisted locally, no account or network access

## Download

Prebuilt installers for macOS and Windows are attached to each [GitHub
Release](../../releases) (built via the CI workflow in `.github/workflows/release.yml`).

- **macOS**: download the `.dmg`, open it, drag Kero to Applications.
- **Windows**: download the `.msi` or `.exe` (NSIS) installer and run it.

## Building from source

### Prerequisites (all platforms)

- [Node.js](https://nodejs.org) 20+
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)

### macOS

- Xcode Command Line Tools: `xcode-select --install`

```bash
npm install
npm run tauri dev    # run locally
npm run tauri build  # produces a .app and .dmg in src-tauri/target/release/bundle/
```

> If `npm run tauri build` fails at the `bundle_dmg.sh` step with a `No space left on device`
> error despite having free disk space, you're likely building inside a sandboxed/virtualized
> macOS environment whose `hdiutil` can't mount a fresh disk image. The `.app` itself still
> builds fine — work around it with `npm run tauri build -- --bundles app` to skip just the
> `.dmg` step. Real macOS runners (including the CI workflow below) aren't affected.

### Windows

- [Microsoft Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
  with the **"Desktop development with C++"** workload (provides the MSVC linker Rust needs)
- Rust installed with the `x86_64-pc-windows-msvc` target (default when installing via
  [rustup](https://rustup.rs) on Windows)
- WebView2 Runtime — already installed on Windows 10 21H2+ and Windows 11; otherwise grab it
  from [Microsoft's WebView2 page](https://developer.microsoft.com/microsoft-edge/webview2/)

```powershell
npm install
npm run tauri dev    # run locally
npm run tauri build  # produces a .msi and an NSIS .exe in src-tauri\target\release\bundle\
```

There's no supported cross-compile path from macOS/Linux to a Windows installer (and vice
versa) — Tauri's bundler needs to run on the target OS. Build natively per platform, or rely on
the CI workflow, which does exactly that in a matrix of `macos-latest` + `windows-latest`
runners and publishes both to the release when you push a `v*` tag.

## Settings

Opened from the tray menu (**Settings…**). Editable: focus/short-break/long-break durations,
sessions before a long break, notification toggle, sound toggle, launch-on-login. Saved to a
local `settings.json` on every change and applied to the running timer immediately.

## Project structure

```
kero/
├── src/                       # frontend (vanilla TS) — the settings window
│   ├── settings.ts            # form <-> local store, applies settings to Rust, phase-end beep
│   └── styles.css
├── index.html                 # settings window entry (the app's only window)
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs             # app builder, tray icon + menu, plugins, setup
│   │   ├── timer.rs           # timer state machine, tokio interval, tray icon/label updates
│   │   └── commands.rs        # menu-invoked actions + the apply_settings IPC command
│   ├── icons/tray/            # per-phase tray icon art (idle/focus/break)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── capabilities/
└── .github/workflows/release.yml  # builds + publishes macOS and Windows installers on tag push
```
