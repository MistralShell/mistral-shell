# Mistral Shell

A glass dock and desktop shell for Windows 11, written in Rust. One small exe, no runtime to install.

![logo](assets/logo128.png)

- Dock with live window previews, folders, a file shelf and widgets (music, CPU/RAM, weather, Claude/Codex usage, device batteries and more)
- Prices on your desktop: crypto, shares, currencies, gold and silver, fear and greed, price alarms, your own portfolio (kept on your PC only) and a TV-style ticker
- Stickers: put your own pictures and GIFs on the desktop, drag to move, wheel to resize
- Internet speed test and free disk space widgets
- Pets: a rabbit, a panda and a capybara that walk, sleep and eat (off by default, Settings > Pets)
- Snow that piles up on the dock: roll it into balls and build a snowman (off by default, Settings > Look & animations)
- Dynamic island: music, lyrics, volume, microphone, files you can drop in and drag out one by one
- Own Start menu, quick settings, per-app volume, notifications
- Animated themes, a theme that follows the time of day, a theme that takes its colours from the album cover
- 6 languages: English, Polish, German, Spanish, French, Ukrainian

**Shortcuts:** `Ctrl+Win+Z` shows or hides the Windows taskbar (works even if the app hangs), `Ctrl+Win+X` mutes the microphone.

## Run

Start `MistralShell.exe`.

**"Windows protected your PC"?** The program is not signed, so Windows SmartScreen warns about it. If you downloaded it from this repository, click **More info**, then **Run anyway**.

**„System Windows ochronił ten komputer”?** Program nie ma podpisu cyfrowego, dlatego Windows ostrzega. Jeśli plik jest z tego repozytorium, kliknij **Więcej informacji**, a potem **Uruchom mimo to**.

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

The app looks for updates in GitHub Releases of the repository given with `-Repo`. The exe that ships next to these sources was built with `-Repo MistralShell/mistral-shell`. **Version 3.3 cannot update itself: download the new exe once by hand.**

For every new version:

1. Raise the version in `Cargo.toml` and `assets/app.rc`
2. Build with `-Repo MistralShell/mistral-shell` and copy the exe next to `build.ps1`
3. Commit, then push a tag such as `v3.7`. The `Release (Windows 11)` workflow makes the release and attaches `MistralShell.exe`

The app compares the tag with its own version and checks the SHA-256 that GitHub lists for the file. It only takes a file named `MistralShell.exe`. The full update has not been tried on a real repository yet, so test it with the first two releases.

## Network use

- `api.open-meteo.com`, `geocoding-api.open-meteo.com`: weather
- `lrclib.net`: lyrics (sends the title and artist)
- `data-api.binance.vision`, `query1.finance.yahoo.com`, `api.alternative.me`: prices and market mood, only for the widgets you turn on
- `speed.cloudflare.com`: internet speed test, only when you click it
- `api.github.com`, `github.com`: updates

## Code map

`main.rs` start-up and wiring, `dock.rs` dock, `pill.rs` dynamic island, `grid.rs` folders and file shelf, `widgets.rs` widgets, `market.rs` prices, `extras.rs` disk space and speed test, `stick.rs` stickers, `pet.rs` pets, `snow.rs` snow, `settings.rs` / `layout.rs` settings, `panels.rs` Start menu and panels, `fx.rs` window animations, `live.rs` music, weather and notifications, `sys.rs` Windows features, `guard.rs` safety process and shortcuts, `update.rs` updates, `loc_table.rs` translations (add with `tools/addloc.js`). `tools/` holds the author's test scripts.

---

### Po polsku, w skrócie

Gotowy program: `MistralShell.exe`. Kod: reszta folderu. Żeby działały aktualizacje, trzeba zbudować program z nazwą repozytorium (`build.ps1 -Repo MistralShell/mistral-shell`), a potem wypchnąć tag, np. `v3.7`. Wersję 3.3 trzeba raz podmienić ręcznie.
