# Mistral Shell

A glass dock and desktop shell for Windows 11, written in Rust. One small exe, no runtime to install.

![logo](assets/logo128.png)

- Dock with live window previews, folders, a file shelf and widgets (music, CPU/RAM, weather, Claude/Codex usage, device batteries and more)
- Dynamic island: music, lyrics, volume, microphone, files you can drop in and drag out one by one
- Own Start menu, quick settings, per-app volume, notifications
- Animated themes, a theme that follows the time of day, a theme that takes its colours from the album cover
- 6 languages: English, Polish, German, Spanish, French, Ukrainian

**Shortcuts:** `Ctrl+Win+Z` shows or hides the Windows taskbar (works even if the app hangs), `Ctrl+Win+X` mutes the microphone.

## Run

Start `MistralShell.exe`. The program is not signed, so Windows SmartScreen may warn on the first start.
It hides the Windows taskbar while it runs and brings it back when it closes. It starts with Windows by default; this can be switched off in Settings > System.
Settings and the error log are in `%APPDATA%\MistralShell`.

## Build

1. Install Rust from <https://rustup.rs>, then run `rustup target add x86_64-pc-windows-gnullvm`
2. Download [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases) (the `ucrt-x86_64` zip; built with 20261215) and unpack it next to `build.ps1`
3. Run:

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1 -Repo owner/name
```

The result is `target\x86_64-pc-windows-gnullvm\release\MistralShell.exe`. Do not put `llvm-mingw\bin` in PATH, it can break the build. `-Dev` makes a faster test build. Quit the app first if it runs from that folder.

## Releases and updates

The app looks for updates in GitHub Releases of the repository given with `-Repo`. **The exe that ships next to these sources was built without a repository, so it cannot update itself.** Build it again with `-Repo` before the first release.

For every new version:

1. Raise the version in `Cargo.toml` and `assets/app.rc`
2. Build with `-Repo owner/name`
3. Create a release with a tag such as `v3.4` and attach `MistralShell.exe` itself (not a zip)

The app compares the tag with its own version and checks the SHA-256 that GitHub lists for the file. The full update has not been tried on a real repository yet, so test it with the first two releases.

## Network use

- `api.open-meteo.com`, `geocoding-api.open-meteo.com`: weather
- `lrclib.net`: lyrics (sends the title and artist)
- `api.github.com`, `github.com`: updates

## Code map

`main.rs` start-up and wiring, `dock.rs` dock, `pill.rs` dynamic island, `grid.rs` folders and file shelf, `widgets.rs` widgets, `settings.rs` / `layout.rs` settings, `panels.rs` Start menu and panels, `fx.rs` window animations, `live.rs` music, weather and notifications, `sys.rs` Windows features, `guard.rs` safety process and shortcuts, `update.rs` updates, `loc_table.rs` translations (add with `tools/addloc.js`). `tools/` holds the author's test scripts.

---

### Po polsku, w skrócie

Gotowy program: `MistralShell.exe`. Kod: reszta folderu. Żeby działały aktualizacje, trzeba zbudować program z nazwą repozytorium (`build.ps1 -Repo nick/nazwa`) i dodawać sam plik `MistralShell.exe` do Releases. Przed publikacją dodaj plik `LICENSE`.
