# Mistral Shell

**A smooth, macOS-inspired shell for Windows 10 and Windows 11.** Free and open source, written in Rust 🦀

Mistral Shell runs quietly in the background and gives Windows a new look: a dock, a top menu bar,
a new clock & calendar flyout, a Launchpad-style start menu, a Spotlight-style search, "Now Playing" music controls,
a Control Center and widgets (weather, calendar, system stats and more).

> 🚧 Early development. See [ROADMAP.md](ROADMAP.md).

## Safe by design
- Mistral Shell **never modifies system files**. It hides the original taskbar and draws its own windows on top.
- **Emergency shortcut: `Ctrl + Alt + Shift + R`** brings the normal Windows look back instantly.
- If it ever crashes, the taskbar is restored on the next start. You can also run `mistral-shell.exe --restore`.
- Closing Mistral Shell restores everything.

## One app for Windows 10 and 11
The same build detects your system: **Mica** glass on Windows 11, **Acrylic** glass on Windows 10.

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
