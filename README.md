# Mistral Shell

**A smooth, macOS-inspired shell for Windows 10 and Windows 11.** Free and open source, written in Rust 🦀

Mistral Shell runs quietly in the background and gives Windows a new look: a dock, a top menu bar,
a new clock & calendar flyout, a Launchpad-style start menu, a Spotlight-style search, "Now Playing" music controls,
a Control Center and widgets (weather, calendar, system stats and more).

> 🚧 Early version (0.1). See [ROADMAP.md](ROADMAP.md).

## Features
| | |
|---|---|
| **Dock** | Magnifying icons, running dots, pin/unpin, drag anything to reorder (even out of the dock), liquid glass edge that bulges and ripples. |
| **Dock widgets** | Music (Spotify, YouTube, any player), CPU, RAM, network, battery, disk, clock, Control Center. Add them in Settings → Widgets. |
| **Launchpad** | All your apps in a full-screen grid with pages and instant search. First button in the dock. |
| **Spotlight** | `Alt + Space`: apps, calculator (`(2+3)*4`, `sqrt(16)`, `15%*200`), units (`10 km to mi`, `100 f to c`), web search. |
| **Control Center** | Wi-Fi, Bluetooth, dark mode, focus, monitor brightness (DDC/CI), volume, now playing, quick actions. |
| **Top bar** | Optional menu bar: Mistral menu (sleep / restart / shut down / lock), app in front, music, sound, clock with calendar. |
| **Calendar** | Month view, today, local events. Click the clock. |
| **Desktop widgets** | Clock with world clocks, weather (Open-Meteo), notes, to-do, pomodoro, countdown, computer stats, music. Drag anywhere. |
| **Hot corners** | Each corner can open all windows, the desktop, Launchpad, Spotlight, Control Center or lock the screen. |
| **Game mode** | Dock and bar hide automatically while a game or video is full screen. |
| **Themes** | Built-in themes with soft, slowly moving colour glows, plus your own themes: every colour can be changed. |
| **Polish + English** | Follows your Windows language. |

## Safe by design
- Mistral Shell **never modifies system files**. It hides the original taskbar and draws its own windows on top.
- **Emergency shortcut: `Ctrl + Alt + Shift + R`** brings the normal Windows look back instantly.
- If it ever crashes, the taskbar is restored on the next start. You can also run `mistral-shell.exe --restore`.
- Closing Mistral Shell restores everything.

## One app for Windows 10 and 11
The same build detects your system: **Mica** glass on Windows 11, blur on Windows 10.

## Privacy
No accounts, no tracking. The only internet requests are: the weather widget (city name to Open-Meteo, only if you add it),
"Check for updates" (GitHub, only when you click it) and web searches you start from Spotlight.

## Download
Get the installer from [Releases](../../releases).

## Build it yourself
Requirements: [Rust](https://rustup.rs), Visual Studio Build Tools with "Desktop development with C++", and:
```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install tauri-cli --version "^2" --locked
```
Run in development mode:
```sh
cargo tauri dev
```
Build the installer:
```sh
cargo tauri build
```
Design preview in a browser (no Tauri needed): `cd ui && trunk serve`, then open http://localhost:1420

## Tech
- **Tauri 2** (Rust) for windows, tray and Windows APIs
- **Leptos** (Rust → WebAssembly) for the user interface
- One shared design system in `ui/styles/tokens.css`: every part of the shell uses the same style

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md). Not affiliated with Apple; no Apple assets are used.

## License
MIT
